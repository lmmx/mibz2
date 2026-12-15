//! Verification & paired benchmark driver for `pair32-collective-mtf-front`.
//!
//! Subcommands:
//!   verify <corpora_dir>                 Run exhaustive PAIR32 algebra, corpus parity, synthetic & malformed checks
//!   front  <file.bz2> [rounds]           Axis A: paired front-only timing on pre-scanned u8 SymBufs
//!   stage  <file.bz2> [rounds]           Axis B: paired scan+front timing (S0 vs P32 vs F1_P32)
//!   seq    <file.bz2> [rounds]           Axis C: paid sequential whole-decode (S0 vs P32 vs F1_P32)
//!   pool   <file.bz2> <W> [rounds]       Axis C: paid parallel pooled decode (S0 vs P32)
//!   cg     <mode> <arm> <file.bz2>       Single-arm deterministic run for Valgrind Callgrind

use mibz2::bits::Bits;
use mibz2::block::{read_item_compact_with_scratch, CompactItem, CompactSymbols, ScanScratch, SymBuf};
use mibz2::open::OpenCells;
use mibz2::pair32::{
    front_compact_pair32, front_compact_v2, front_compact_v3, front_compact_v4, mtf_compact_pair32,
    read_item_fused_pair32, read_item_fused_s0, verify_pair32_algebra, FusedFrontItem,
};
use mibz2::runs::{self, Runs};
use mibz2::{Error, ErrorKind, Kernels, Scratch};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

// ----------------------------------------------------------------------------
// High-resolution process CPU clock (CLOCK_PROCESS_CPUTIME_ID) & VmHWM
// ----------------------------------------------------------------------------

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;

#[inline]
fn proc_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn vm_hwm_kib() -> u64 {
    if let Ok(txt) = std::fs::read_to_string("/proc/self/status") {
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

#[inline]
fn fold64(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let chunks = data.chunks_exact(8);
    let rem = chunks.remainder();
    for c in chunks {
        let v = u64::from_le_bytes(c.try_into().unwrap());
        h = (h ^ v).wrapping_mul(0x100_0000_01b3);
    }
    for &b in rem {
        h = (h ^ (b as u64)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

// ----------------------------------------------------------------------------
// Stream helpers: pre-scan compact u8 blocks, stage runner, seq decoder
// ----------------------------------------------------------------------------

#[inline]
fn align_byte_bits(br: &mut Bits) {
    let rem = (8 - (br.bit_pos() & 7)) & 7;
    if rem > 0 {
        br.skip(rem as u32);
    }
}

fn prescan_compact(data: &[u8]) -> Result<Vec<CompactSymbols>, ErrorKind> {
    let mut br = Bits::at(data, 0);
    let end_bit = (data.len() as u64) * 8;
    let mut sc = ScanScratch::default();
    let mut blocks = Vec::new();
    while br.bit_pos() < end_bit {
        let h0 = br.bits(8);
        let h1 = br.bits(8);
        let h2 = br.bits(8);
        let h3 = br.bits(8);
        if br.overran() {
            return Err(ErrorKind::Truncated);
        }
        if h0 != b'B' as u32 || h1 != b'Z' as u32 || h2 != b'h' as u32 || !(b'1' as u32..=b'9' as u32).contains(&h3) {
            return Err(ErrorKind::NotBz2);
        }
        let level = h3 - b'0' as u32;
        loop {
            match read_item_compact_with_scratch(&mut br, level, SymBuf::default(), &mut sc) {
                Ok((CompactItem::Block(b), _)) => blocks.push(b),
                Ok((CompactItem::End(_), _)) => {
                    align_byte_bits(&mut br);
                    break;
                }
                Err((e, _)) => return Err(e),
            }
        }
    }
    Ok(blocks)
}

#[derive(Clone, Copy, Debug)]
enum FrontArm {
    S0Stock,
    P32Lin,
    P32Quad,
    P3264b,
    P32QuadS32,
    P32LinS32,
    P3264bS32,
    S1Step32Cold,
    P32v2Lin,
    P32v2Quad,
    P32v264bLin,
    P32v2LinU8s,
    P32v3Lin,
    P32v364bLin,
    P32v364bU8s,
    P32v464bU8s,
    P32v432bU8s,
}

impl FrontArm {
    fn name(self) -> &'static str {
        match self {
            Self::S0Stock => "S0_stock",
            Self::P32Lin => "P32_lin",
            Self::P32Quad => "P32_quad",
            Self::P3264b => "P32_64b",
            Self::P32QuadS32 => "P32_quad_s32",
            Self::P32LinS32 => "P32_lin_s32",
            Self::P3264bS32 => "P32_64b_s32",
            Self::S1Step32Cold => "S1_step32_cold",
            Self::P32v2Lin => "P32v2_lin",
            Self::P32v2Quad => "P32v2_quad",
            Self::P32v264bLin => "P32v2_64b_lin",
            Self::P32v2LinU8s => "P32v2_lin_u8s",
            Self::P32v3Lin => "P32v3_lin",
            Self::P32v364bLin => "P32v3_64b_lin",
            Self::P32v364bU8s => "P32v3_64b_u8s",
            Self::P32v464bU8s => "P32v4_64b_u8s",
            Self::P32v432bU8s => "P32v4_32b_u8s",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        match s {
            "S0_stock" | "s0" => Some(Self::S0Stock),
            "P32_lin" => Some(Self::P32Lin),
            "P32_quad" => Some(Self::P32Quad),
            "P32_64b" => Some(Self::P3264b),
            "P32_quad_s32" => Some(Self::P32QuadS32),
            "P32_lin_s32" => Some(Self::P32LinS32),
            "P32_64b_s32" => Some(Self::P3264bS32),
            "S1_step32_cold" => Some(Self::S1Step32Cold),
            "P32v2_lin" => Some(Self::P32v2Lin),
            "P32v2_quad" => Some(Self::P32v2Quad),
            "P32v2_64b_lin" => Some(Self::P32v264bLin),
            "P32v2_lin_u8s" => Some(Self::P32v2LinU8s),
            "P32v3_lin" => Some(Self::P32v3Lin),
            "P32v3_64b_lin" => Some(Self::P32v364bLin),
            "P32v3_64b_u8s" => Some(Self::P32v364bU8s),
            "P32v4_64b_u8s" => Some(Self::P32v464bU8s),
            "P32v4_32b_u8s" => Some(Self::P32v432bU8s),
            _ => None,
        }
    }
}

fn run_front_arm(blocks: &[CompactSymbols], arm: FrontArm, k: Kernels) -> Result<(u64, usize), ErrorKind> {
    let mut r = Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut total_rows = 0u64;
    let mut total_recs = 0usize;
    for b in blocks {
        if runs::takes_runs_compact(b) {
            let n = match arm {
                FrontArm::S0Stock => runs::front_compact_pub(b, &mut r, k)?,
                FrontArm::P32Lin => front_compact_pair32::<0>(b, &mut r, k)?,
                FrontArm::P32Quad => front_compact_pair32::<1>(b, &mut r, k)?,
                FrontArm::P3264b => front_compact_pair32::<2>(b, &mut r, k)?,
                FrontArm::P32QuadS32 => front_compact_pair32::<3>(b, &mut r, k)?,
                FrontArm::P32LinS32 => front_compact_pair32::<4>(b, &mut r, k)?,
                FrontArm::P3264bS32 => front_compact_pair32::<5>(b, &mut r, k)?,
                FrontArm::S1Step32Cold => front_compact_v2::<0>(b, &mut r, k)?,
                FrontArm::P32v2Lin => front_compact_v2::<1>(b, &mut r, k)?,
                FrontArm::P32v2Quad => front_compact_v2::<2>(b, &mut r, k)?,
                FrontArm::P32v264bLin => front_compact_v2::<3>(b, &mut r, k)?,
                FrontArm::P32v2LinU8s => front_compact_v2::<4>(b, &mut r, k)?,
                FrontArm::P32v3Lin => front_compact_v3::<0>(b, &mut r, k)?,
                FrontArm::P32v364bLin => front_compact_v3::<1>(b, &mut r, k)?,
                FrontArm::P32v364bU8s => front_compact_v3::<2>(b, &mut r, k)?,
                FrontArm::P32v464bU8s => front_compact_v4::<0>(b, &mut r, k)?,
                FrontArm::P32v432bU8s => front_compact_v4::<1>(b, &mut r, k)?,
            };
            total_rows += n as u64;
            total_recs += r.records().len();
            black_box(r.records().as_ptr());
        } else {
            let n = match arm {
                FrontArm::S0Stock => mibz2::mtf::mtf_compact_pub(b, &mut ll, &mut counts, k)?,
                _ => mtf_compact_pair32(b, &mut ll, &mut counts, k)?,
            };
            total_rows += n as u64;
            black_box(ll.as_ptr());
        }
    }
    Ok((total_rows, total_recs))
}

#[derive(Clone, Copy, Debug)]
enum StageArm {
    S0Stock,
    P32QuadS32,
    P3264bS32,
    F1P32,
    F2S0,
}

impl StageArm {
    fn name(self) -> &'static str {
        match self {
            Self::S0Stock => "S0_stage",
            Self::P32QuadS32 => "P32_quad_s32_stage",
            Self::P3264bS32 => "P32_64b_s32_stage",
            Self::F1P32 => "F1_P32_stage",
            Self::F2S0 => "F2_S0_stage",
        }
    }
    fn from_name(s: &str) -> Option<Self> {
        match s {
            "S0_stage" | "s0" => Some(Self::S0Stock),
            "P32_quad_s32_stage" | "p32" => Some(Self::P32QuadS32),
            "P32_64b_s32_stage" | "p32_64b" => Some(Self::P3264bS32),
            "F1_P32_stage" | "f1_p32" => Some(Self::F1P32),
            "F2_S0_stage" | "f2_s0" => Some(Self::F2S0),
            _ => None,
        }
    }
}

fn run_stage_arm(data: &[u8], arm: StageArm, k: Kernels) -> Result<(u64, usize), ErrorKind> {
    let mut br = Bits::at(data, 0);
    let end_bit = (data.len() as u64) * 8;
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut r = Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut total_rows = 0u64;
    let mut total_recs = 0usize;
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut streams = 0usize;
    while br.bit_pos() < end_bit {
        let h0 = br.bits(8);
        let h1 = br.bits(8);
        let h2 = br.bits(8);
        let h3 = br.bits(8);
        if br.overran() {
            return Err(if streams > 0 { ErrorKind::TrailingData } else { ErrorKind::NotBz2 });
        }
        if h0 != b'B' as u32 || h1 != b'Z' as u32 || h2 != b'h' as u32 || !(b'1' as u32..=b'9' as u32).contains(&h3) {
            return Err(if streams > 0 { ErrorKind::TrailingData } else { ErrorKind::NotBz2 });
        }
        streams += 1;
        let level = h3 - b'0' as u32;
        loop {
            match arm {
                StageArm::F1P32 | StageArm::F2S0 => {
                    let (item, back) = if matches!(arm, StageArm::F2S0) {
                        read_item_fused_s0(&mut br, level, syms, &mut r, &mut sc, k)
                    } else {
                        read_item_fused_pair32(&mut br, level, syms, &mut r, &mut sc, k)
                    }
                    .map_err(|(e, _)| if br.overran() { ErrorKind::Truncated } else { e })?;
                    syms = back;
                    match item {
                        FusedFrontItem::End(_) => {
                            align_byte_bits(&mut br);
                            break;
                        }
                        FusedFrontItem::Runs { n, .. } => {
                            total_rows += n as u64;
                            total_recs += r.records().len();
                            black_box(r.records().as_ptr());
                        }
                        FusedFrontItem::Column(b) => {
                            if runs::takes_runs_compact(&b) {
                                let n = if matches!(arm, StageArm::F2S0) {
                                    runs::front_compact_pub(&b, &mut r, k)?
                                } else {
                                    front_compact_pair32::<3>(&b, &mut r, k)?
                                };
                                total_rows += n as u64;
                                total_recs += r.records().len();
                            } else {
                                let n = if matches!(arm, StageArm::F2S0) {
                                    mibz2::mtf::mtf_compact_pub(&b, &mut ll, &mut counts, k)?
                                } else {
                                    mtf_compact_pair32(&b, &mut ll, &mut counts, k)?
                                };
                                total_rows += n as u64;
                            }
                            syms = b.syms;
                        }
                    }
                }
                _ => {
                    let (item, back) = read_item_compact_with_scratch(&mut br, level, syms, &mut sc)
                        .map_err(|(e, _)| if br.overran() { ErrorKind::Truncated } else { e })?;
                    match item {
                        CompactItem::End(_) => {
                            syms = back.unwrap_or_default();
                            align_byte_bits(&mut br);
                            break;
                        }
                        CompactItem::Block(b) => {
                            if runs::takes_runs_compact(&b) {
                                let n = match arm {
                                    StageArm::S0Stock => runs::front_compact_pub(&b, &mut r, k)?,
                                    StageArm::P32QuadS32 => front_compact_pair32::<3>(&b, &mut r, k)?,
                                    StageArm::P3264bS32 => front_compact_pair32::<5>(&b, &mut r, k)?,
                                    StageArm::F1P32 | StageArm::F2S0 => unreachable!(),
                                };
                                total_rows += n as u64;
                                total_recs += r.records().len();
                                black_box(r.records().as_ptr());
                            } else {
                                let n = match arm {
                                    StageArm::S0Stock => mibz2::mtf::mtf_compact_pub(&b, &mut ll, &mut counts, k)?,
                                    _ => mtf_compact_pair32(&b, &mut ll, &mut counts, k)?,
                                };
                                total_rows += n as u64;
                                black_box(ll.as_ptr());
                            }
                            syms = b.syms;
                        }
                    }
                }
            }
        }
    }
    Ok((total_rows, total_recs))
}

/// Paid sequential whole-decoder (using production OpenCells + RLE1 + CRC32)
fn decode_seq_arm(data: &[u8], arm: StageArm, k: Kernels) -> Result<Vec<u8>, Error> {
    if matches!(arm, StageArm::S0Stock) {
        return mibz2::decode_with::<OpenCells>(data, k);
    }
    if data.is_empty() {
        return Err(Error::new(ErrorKind::Empty));
    }
    let mut br = Bits::at(data, 0);
    let end_bit = (data.len() as u64) * 8;
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut s = Scratch::<OpenCells>::default();
    let mut out = Vec::with_capacity(data.len() * 4);
    let mut block_idx = 0u64;
    let mut streams = 0usize;

    while br.bit_pos() < end_bit {
        let sbit = br.bit_pos();
        let h0 = br.bits(8);
        let h1 = br.bits(8);
        let h2 = br.bits(8);
        let h3 = br.bits(8);
        if br.overran() {
            return Err(Error {
                kind: if streams > 0 { ErrorKind::TrailingData } else { ErrorKind::NotBz2 },
                block: Some(block_idx),
                bit: Some(sbit),
            });
        }
        if h0 != b'B' as u32 || h1 != b'Z' as u32 || h2 != b'h' as u32 || !(b'1' as u32..=b'9' as u32).contains(&h3) {
            return Err(Error {
                kind: if streams > 0 { ErrorKind::TrailingData } else { ErrorKind::NotBz2 },
                block: Some(block_idx),
                bit: Some(sbit),
            });
        }
        streams += 1;
        let level = h3 - b'0' as u32;
        let mut combined = 0u32;
        loop {
            let bbit = br.bit_pos();
            match arm {
                StageArm::F1P32 | StageArm::F2S0 => {
                    let (item, back) = if matches!(arm, StageArm::F2S0) {
                        read_item_fused_s0(&mut br, level, syms, &mut s.runs_mut(), &mut sc, k)
                    } else {
                        read_item_fused_pair32(&mut br, level, syms, &mut s.runs_mut(), &mut sc, k)
                    }
                    .map_err(|(kind, _)| Error {
                        kind: if br.overran() { ErrorKind::Truncated } else { kind },
                        block: Some(block_idx),
                        bit: Some(bbit),
                    })?;
                    syms = back;
                    match item {
                        FusedFrontItem::End(stored) => {
                            if br.overran() {
                                return Err(Error { kind: ErrorKind::Truncated, block: Some(block_idx), bit: Some(bbit) });
                            }
                            if combined != stored {
                                return Err(Error {
                                    kind: ErrorKind::StreamCrc { stored, computed: combined },
                                    block: Some(block_idx),
                                    bit: Some(bbit),
                                });
                            }
                            align_byte_bits(&mut br);
                            break;
                        }
                        FusedFrontItem::Runs { crc, orig_ptr, n, .. } => {
                            let bcrc = mibz2::finish_runs_block_pub(&mut s, n, orig_ptr, crc, k, &mut out)
                                .map_err(|kind| Error { kind, block: Some(block_idx), bit: Some(bbit) })?;
                            combined = combined.rotate_left(1) ^ bcrc;
                            block_idx += 1;
                        }
                        FusedFrontItem::Column(b) => {
                            let bcrc = mibz2::decode_block_compact_pair32_pub(&b, 3, k, &mut s, &mut out)
                                .map_err(|kind| Error { kind, block: Some(block_idx), bit: Some(bbit) })?;
                            combined = combined.rotate_left(1) ^ bcrc;
                            syms = b.syms;
                            block_idx += 1;
                        }
                    }
                }
                StageArm::P32QuadS32 | StageArm::P3264bS32 => {
                    let mode = if matches!(arm, StageArm::P32QuadS32) { 3u8 } else { 5u8 };
                    let (item, back) = read_item_compact_with_scratch(&mut br, level, syms, &mut sc)
                        .map_err(|(kind, _)| Error {
                            kind: if br.overran() { ErrorKind::Truncated } else { kind },
                            block: Some(block_idx),
                            bit: Some(bbit),
                        })?;
                    match item {
                        CompactItem::End(stored) => {
                            syms = back.unwrap_or_default();
                            if br.overran() {
                                return Err(Error { kind: ErrorKind::Truncated, block: Some(block_idx), bit: Some(bbit) });
                            }
                            if combined != stored {
                                return Err(Error {
                                    kind: ErrorKind::StreamCrc { stored, computed: combined },
                                    block: Some(block_idx),
                                    bit: Some(bbit),
                                });
                            }
                            align_byte_bits(&mut br);
                            break;
                        }
                        CompactItem::Block(b) => {
                            let bcrc = mibz2::decode_block_compact_pair32_pub(&b, mode, k, &mut s, &mut out)
                                .map_err(|kind| Error { kind, block: Some(block_idx), bit: Some(bbit) })?;
                            combined = combined.rotate_left(1) ^ bcrc;
                            syms = b.syms;
                            block_idx += 1;
                        }
                    }
                }
                StageArm::S0Stock => unreachable!(),
            }
        }
    }
    Ok(out)
}

// ----------------------------------------------------------------------------
// Verification Suite (Rule 0)
// ----------------------------------------------------------------------------

fn verify_all(corpora_dir: &Path) -> Result<(), String> {
    let k = Kernels::detect();
    verify_pair32_algebra()?;
    println!("[PASS] PAIR32 algebra: 961/961 (n1,n2) pairs exact across lin, quad, 64b");

    // 1. Real corpora parity
    let names = ["wikidata.bz2", "text.bz2", "runs.bz2", "records.bz2", "random.bz2"];
    for name in names {
        let p = corpora_dir.join(name);
        if !p.exists() {
            return Err(format!("missing corpus {}", p.display()));
        }
        let data = std::fs::read(&p).map_err(|e| e.to_string())?;
        let ref_out = mibz2::decode(&data).map_err(|e| format!("ref decode {name}: {e:?}"))?;
        let ref_fold = fold64(&ref_out);

        // Exact Runs record-by-record parity across all Axis A arms
        let blocks = prescan_compact(&data).map_err(|e| format!("prescan {name}: {e:?}"))?;
        let mut r_ref = Runs::default();
        let mut r_arm = Runs::default();
        let mut ll_ref = Vec::new();
        let mut ll_arm = Vec::new();
        let mut c_ref = [0u32; 256];
        let mut c_arm = [0u32; 256];
        for (bi, b) in blocks.iter().enumerate() {
            if runs::takes_runs_compact(b) {
                let n0 = runs::front_compact_pub(b, &mut r_ref, k).map_err(|e| format!("{name} b{bi} ref: {e:?}"))?;
                for arm in [
                    FrontArm::P32Lin,
                    FrontArm::P32Quad,
                    FrontArm::P3264b,
                    FrontArm::P32QuadS32,
                    FrontArm::P32LinS32,
                    FrontArm::P3264bS32,
                    FrontArm::S1Step32Cold,
                    FrontArm::P32v2Lin,
                    FrontArm::P32v2Quad,
                    FrontArm::P32v264bLin,
                    FrontArm::P32v2LinU8s,
                    FrontArm::P32v3Lin,
                    FrontArm::P32v364bLin,
                    FrontArm::P32v364bU8s,
                    FrontArm::P32v464bU8s,
                    FrontArm::P32v432bU8s,
                ] {
                    let n1 = match arm {
                        FrontArm::P32Lin => front_compact_pair32::<0>(b, &mut r_arm, k),
                        FrontArm::P32Quad => front_compact_pair32::<1>(b, &mut r_arm, k),
                        FrontArm::P3264b => front_compact_pair32::<2>(b, &mut r_arm, k),
                        FrontArm::P32QuadS32 => front_compact_pair32::<3>(b, &mut r_arm, k),
                        FrontArm::P32LinS32 => front_compact_pair32::<4>(b, &mut r_arm, k),
                        FrontArm::P3264bS32 => front_compact_pair32::<5>(b, &mut r_arm, k),
                        FrontArm::S1Step32Cold => front_compact_v2::<0>(b, &mut r_arm, k),
                        FrontArm::P32v2Lin => front_compact_v2::<1>(b, &mut r_arm, k),
                        FrontArm::P32v2Quad => front_compact_v2::<2>(b, &mut r_arm, k),
                        FrontArm::P32v264bLin => front_compact_v2::<3>(b, &mut r_arm, k),
                        FrontArm::P32v2LinU8s => front_compact_v2::<4>(b, &mut r_arm, k),
                        FrontArm::P32v3Lin => front_compact_v3::<0>(b, &mut r_arm, k),
                        FrontArm::P32v364bLin => front_compact_v3::<1>(b, &mut r_arm, k),
                        FrontArm::P32v364bU8s => front_compact_v3::<2>(b, &mut r_arm, k),
                        FrontArm::P32v464bU8s => front_compact_v4::<0>(b, &mut r_arm, k),
                        FrontArm::P32v432bU8s => front_compact_v4::<1>(b, &mut r_arm, k),
                        FrontArm::S0Stock => unreachable!(),
                    }
                    .map_err(|e| format!("{name} b{bi} {}: {e:?}", arm.name()))?;
                    if n1 != n0 || r_arm.records() != r_ref.records() {
                        return Err(format!("{name} b{bi} {}: Runs mismatch (n={n1} vs {n0})", arm.name()));
                    }
                }
            } else {
                let n0 = mibz2::mtf::mtf_compact_pub(b, &mut ll_ref, &mut c_ref, k)
                    .map_err(|e| format!("{name} b{bi} mtf ref: {e:?}"))?;
                let n1 = mtf_compact_pair32(b, &mut ll_arm, &mut c_arm, k)
                    .map_err(|e| format!("{name} b{bi} mtf pair32: {e:?}"))?;
                if n1 != n0 || ll_arm != ll_ref || c_arm != c_ref {
                    return Err(format!("{name} b{bi} mtf_pair32 mismatch"));
                }
            }
        }

        // Exact end-to-end seq parity for P32_quad_s32, P32_64b_s32, F1_P32, F2_S0
        for arm in [StageArm::P32QuadS32, StageArm::P3264bS32, StageArm::F1P32, StageArm::F2S0] {
            let out = decode_seq_arm(&data, arm, k).map_err(|e| format!("{name} {}: {e:?}", arm.name()))?;
            if out.len() != ref_out.len() || fold64(&out) != ref_fold || out != ref_out {
                return Err(format!("{name} {}: decoded output mismatch", arm.name()));
            }
        }
        // Exact parallel pooled parity (2T)
        let pool_out = mibz2::decode_pooled_pair32_pub(&data, 2)
            .map_err(|e| format!("{name} pool_pair32: {e:?}"))?;
        if pool_out != ref_out {
            return Err(format!("{name} pool_pair32 output mismatch"));
        }
        println!(
            "[PASS] {name:12}: {:3} blks, {:9} B, fold={ref_fold:016x} (all Axis A/B/C arms exact)",
            blocks.len(),
            ref_out.len()
        );
    }

    // 2. Malformed-input ErrorKind parity suite
    let wiki = std::fs::read(corpora_dir.join("wikidata.bz2")).map_err(|e| e.to_string())?;
    let mut bad_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("short_magic", b"BZ".to_vec()),
        ("bad_magic", b"XXXX12345678".to_vec()),
        ("bad_level", b"BZh012345678".to_vec()),
        ("trunc_hdr", wiki[..8].to_vec()),
        ("trunc_mid_blk", wiki[..512].to_vec()),
        ("trunc_payload", wiki[..wiki.len() / 2].to_vec()),
        ("trunc_trailer", wiki[..wiki.len() - 2].to_vec()),
    ];
    // Corrupted block magic
    let mut bad_bmagic = wiki[..2048].to_vec();
    bad_bmagic[4] ^= 0xff;
    bad_cases.push(("bad_block_magic", bad_bmagic));
    // Randomised bit set (bit 7 of byte 14 in first block)
    let mut rand_bit = wiki[..4096].to_vec();
    rand_bit[14] |= 0x80;
    bad_cases.push(("randomised", rand_bit));
    // Corrupted block CRC
    let mut bad_bcrc = wiki.clone();
    bad_bcrc[10] ^= 0x01;
    bad_cases.push(("bad_block_crc", bad_bcrc));
    // Corrupted stream CRC
    let mut bad_scrc = wiki.clone();
    let n = bad_scrc.len();
    bad_scrc[n - 1] ^= 0x01;
    bad_cases.push(("bad_stream_crc", bad_scrc));
    // Trailing garbage
    let mut trailing = wiki.clone();
    trailing.extend_from_slice(b"GARBAGE");
    bad_cases.push(("trailing_garbage", trailing));

    for (label, buf) in &bad_cases {
        let r0 = mibz2::decode(buf).map(|_| ()).map_err(|e| e.kind);
        for arm in [StageArm::P32QuadS32, StageArm::F1P32, StageArm::F2S0] {
            let r1 = decode_seq_arm(buf, arm, k).map(|_| ()).map_err(|e| e.kind);
            if r1 != r0 {
                return Err(format!("malformed {label} {}: got {r1:?}, want {r0:?}", arm.name()));
            }
        }
        let r2 = mibz2::decode_pooled_pair32_pub(buf, 2).map(|_| ()).map_err(|e| e.kind);
        // Note: decode_pooled matches decode_parallel error kinds
        let r2_ref = mibz2::decode_parallel(buf, 2).map(|_| ()).map_err(|e| e.kind);
        if r2 != r2_ref {
            return Err(format!("malformed {label} pool_pair32: got {r2:?}, want {r2_ref:?}"));
        }
    }
    println!("[PASS] malformed parity: {}/{} cases exact", bad_cases.len(), bad_cases.len());

    // 3. wikidata_x4 full parity check (seq + pool W=2)
    let x4_path = corpora_dir.join("wikidata_x4.bz2");
    if x4_path.exists() {
        let x4 = std::fs::read(&x4_path).map_err(|e| e.to_string())?;
        let r0 = mibz2::decode_parallel(&x4, 2).map_err(|e| format!("x4 ref: {e:?}"))?;
        let f0 = fold64(&r0);
        let r1 = decode_seq_arm(&x4, StageArm::P32QuadS32, k).map_err(|e| format!("x4 p32: {e:?}"))?;
        let r2 = decode_seq_arm(&x4, StageArm::F1P32, k).map_err(|e| format!("x4 f1_p32: {e:?}"))?;
        let r2s = decode_seq_arm(&x4, StageArm::F2S0, k).map_err(|e| format!("x4 f2_s0: {e:?}"))?;
        let r3 = mibz2::decode_pooled_pair32_pub(&x4, 2).map_err(|e| format!("x4 pool_p32: {e:?}"))?;
        if r1.len() != r0.len() || fold64(&r1) != f0 || r2.len() != r0.len() || fold64(&r2) != f0 || r2s.len() != r0.len() || fold64(&r2s) != f0 || r3.len() != r0.len() || fold64(&r3) != f0 {
            return Err("wikidata_x4 parity mismatch".into());
        }
        println!("[PASS] wikidata_x4.bz2: {} B, fold={f0:016x} (seq P32/F1_P32/F2_S0 & pool W=2 exact)", r0.len());
    }
    Ok(())
}

// ----------------------------------------------------------------------------
// Paired Alternating Benchmark Runners
// ----------------------------------------------------------------------------

fn median_f64(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn summarize_ratios(label: &str, base_ms: &[f64], arm_ms: &[f64]) {
    let mut ratios: Vec<f64> = arm_ms.iter().zip(base_ms).map(|(a, b)| a / b).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let mut b_sorted = base_ms.to_vec();
    let mut a_sorted = arm_ms.to_vec();
    let b_med = median_f64(&mut b_sorted);
    let a_med = median_f64(&mut a_sorted);
    let r_med = median_f64(&mut ratios);
    let n = ratios.len();
    // Exact order-statistic CI indices for common n
    let (lo_i, hi_i) = match n {
        5 => (0, 4),
        7 => (0, 6),
        9 => (1, 7),
        11 => (1, 9),
        13 => (2, 10),
        _ => (0, n - 1),
    };
    println!(
        "{label:22} med_ms={a_med:8.2} (base={b_med:8.2}) ratio={r_med:.4}x [{:.4}, {:.4}] wins={wins}/{n}",
        ratios[lo_i], ratios[hi_i]
    );
}

fn bench_front(path: &Path, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    let blocks = prescan_compact(&data).expect("prescan");
    let arms = [
        FrontArm::S0Stock,
        FrontArm::P32Lin,
        FrontArm::P32Quad,
        FrontArm::P3264b,
        FrontArm::P32QuadS32,
        FrontArm::P32LinS32,
        FrontArm::P3264bS32,
    ];
    // Warmup
    for &a in &arms {
        black_box(run_front_arm(&blocks, a, k).unwrap());
    }
    let mut cpu_ms = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in order {
            let t0 = proc_cpu_ns();
            let res = run_front_arm(&blocks, arms[idx], k).unwrap();
            let dt = (proc_cpu_ns() - t0) as f64 / 1e6;
            black_box(res);
            cpu_ms[idx].push(dt);
        }
    }
    println!("=== FRONT ({}, {} blks, n={}) ===", path.file_name().unwrap().to_string_lossy(), blocks.len(), rounds);
    for (i, &a) in arms.iter().enumerate() {
        summarize_ratios(a.name(), &cpu_ms[0], &cpu_ms[i]);
    }
}

fn bench_front2(path: &Path, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    let blocks = prescan_compact(&data).expect("prescan");
    let arms = [
        FrontArm::S0Stock,
        FrontArm::S1Step32Cold,
        FrontArm::P32v2Lin,
        FrontArm::P32v2Quad,
        FrontArm::P32v264bLin,
        FrontArm::P32v2LinU8s,
    ];
    for &a in &arms {
        black_box(run_front_arm(&blocks, a, k).unwrap());
    }
    let mut cpu_ms = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in order {
            let t0 = proc_cpu_ns();
            let res = run_front_arm(&blocks, arms[idx], k).unwrap();
            let dt = (proc_cpu_ns() - t0) as f64 / 1e6;
            black_box(res);
            cpu_ms[idx].push(dt);
        }
    }
    println!(
        "=== FRONT2 ({}, {} blks, n={}) ===",
        path.file_name().unwrap().to_string_lossy(),
        blocks.len(),
        rounds
    );
    for (i, &a) in arms.iter().enumerate() {
        summarize_ratios(a.name(), &cpu_ms[0], &cpu_ms[i]);
    }
}

fn bench_front3(path: &Path, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    let blocks = prescan_compact(&data).expect("prescan");
    let arms = [
        FrontArm::S0Stock,
        FrontArm::P32v3Lin,
        FrontArm::P32v364bLin,
        FrontArm::P32v364bU8s,
    ];
    for &a in &arms {
        black_box(run_front_arm(&blocks, a, k).unwrap());
    }
    let mut cpu_ms = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in order {
            let t0 = proc_cpu_ns();
            let res = run_front_arm(&blocks, arms[idx], k).unwrap();
            let dt = (proc_cpu_ns() - t0) as f64 / 1e6;
            black_box(res);
            cpu_ms[idx].push(dt);
        }
    }
    println!(
        "=== FRONT3 ({}, {} blks, n={}) ===",
        path.file_name().unwrap().to_string_lossy(),
        blocks.len(),
        rounds
    );
    for (i, &a) in arms.iter().enumerate() {
        summarize_ratios(a.name(), &cpu_ms[0], &cpu_ms[i]);
    }
}

fn bench_front4(path: &Path, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    let blocks = prescan_compact(&data).expect("prescan");
    let arms = [
        FrontArm::S0Stock,
        FrontArm::P32v364bU8s,
        FrontArm::P32v464bU8s,
        FrontArm::P32v432bU8s,
    ];
    for &a in &arms {
        black_box(run_front_arm(&blocks, a, k).unwrap());
    }
    let mut cpu_ms = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in order {
            let t0 = proc_cpu_ns();
            let res = run_front_arm(&blocks, arms[idx], k).unwrap();
            let dt = (proc_cpu_ns() - t0) as f64 / 1e6;
            black_box(res);
            cpu_ms[idx].push(dt);
        }
    }
    println!(
        "=== FRONT4 ({}, {} blks, n={}) ===",
        path.file_name().unwrap().to_string_lossy(),
        blocks.len(),
        rounds
    );
    for (i, &a) in arms.iter().enumerate() {
        summarize_ratios(a.name(), &cpu_ms[0], &cpu_ms[i]);
    }
}

fn bench_stage(path: &Path, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    let arms = [
        StageArm::S0Stock,
        StageArm::F1P32,
        StageArm::F2S0,
    ];
    for &a in &arms {
        black_box(run_stage_arm(&data, a, k).unwrap());
    }
    let mut cpu_ms = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in order {
            let t0 = proc_cpu_ns();
            let res = run_stage_arm(&data, arms[idx], k).unwrap();
            let dt = (proc_cpu_ns() - t0) as f64 / 1e6;
            black_box(res);
            cpu_ms[idx].push(dt);
        }
    }
    println!("=== STAGE scan+front ({}, n={}, VmHWM={} KiB) ===", path.file_name().unwrap().to_string_lossy(), rounds, vm_hwm_kib());
    for (i, &a) in arms.iter().enumerate() {
        summarize_ratios(a.name(), &cpu_ms[0], &cpu_ms[i]);
    }
}

fn bench_seq(path: &Path, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    let arms = [
        StageArm::S0Stock,
        StageArm::F2S0,
    ];
    for &a in &arms {
        black_box(decode_seq_arm(&data, a, k).unwrap());
    }
    let mut cpu_ms = vec![Vec::with_capacity(rounds); arms.len()];
    let mut wall_ms = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in order {
            let w0 = Instant::now();
            let c0 = proc_cpu_ns();
            let out = decode_seq_arm(&data, arms[idx], k).unwrap();
            let dc = (proc_cpu_ns() - c0) as f64 / 1e6;
            let dw = w0.elapsed().as_secs_f64() * 1e3;
            black_box(out.len());
            cpu_ms[idx].push(dc);
            wall_ms[idx].push(dw);
        }
    }
    println!("=== SEQ whole-decode ({}, n={}, VmHWM={} KiB) ===", path.file_name().unwrap().to_string_lossy(), rounds, vm_hwm_kib());
    for (i, &a) in arms.iter().enumerate() {
        summarize_ratios(a.name(), &cpu_ms[0], &cpu_ms[i]);
    }
}

fn bench_pool(path: &Path, threads: usize, rounds: usize) {
    let data = std::fs::read(path).expect("read corpus");
    black_box(mibz2::decode_parallel(&data, threads).unwrap());
    black_box(mibz2::decode_pooled_pair32_pub(&data, threads).unwrap());
    let mut c0s = Vec::with_capacity(rounds);
    let mut c1s = Vec::with_capacity(rounds);
    let mut w0s = Vec::with_capacity(rounds);
    let mut w1s = Vec::with_capacity(rounds);
    for r in 0..rounds {
        for &which in if r % 2 == 0 { &[0, 1] } else { &[1, 0] } {
            let tw = Instant::now();
            let tc = proc_cpu_ns();
            let out = if which == 0 {
                mibz2::decode_parallel(&data, threads).unwrap()
            } else {
                mibz2::decode_pooled_pair32_pub(&data, threads).unwrap()
            };
            let dc = (proc_cpu_ns() - tc) as f64 / 1e6;
            let dw = tw.elapsed().as_secs_f64() * 1e3;
            black_box(out.len());
            if which == 0 {
                c0s.push(dc);
                w0s.push(dw);
            } else {
                c1s.push(dc);
                w1s.push(dw);
            }
        }
    }
    println!(
        "=== POOL W={threads} whole-decode ({}, n={}, VmHWM={} KiB) ===",
        path.file_name().unwrap().to_string_lossy(),
        rounds,
        vm_hwm_kib()
    );
    summarize_ratios("S0_pool CPU", &c0s, &c0s);
    summarize_ratios("P32_pool CPU", &c0s, &c1s);
    summarize_ratios("P32_pool WALL", &w0s, &w1s);
}

fn run_callgrind(mode: &str, arm_name: &str, path: &Path) {
    let k = Kernels::detect();
    let data = std::fs::read(path).expect("read corpus");
    match mode {
        "front" => {
            let blocks = prescan_compact(&data).expect("prescan");
            let arm = FrontArm::from_name(arm_name).expect("unknown front arm");
            let res = run_front_arm(&blocks, arm, k).expect("front");
            println!("cg front {} rows={} recs={}", arm.name(), res.0, res.1);
        }
        "stage" => {
            let arm = StageArm::from_name(arm_name).expect("unknown stage arm");
            let res = run_stage_arm(&data, arm, k).expect("stage");
            println!("cg stage {} rows={} recs={}", arm.name(), res.0, res.1);
        }
        "seq" => {
            let arm = StageArm::from_name(arm_name).expect("unknown seq arm");
            let out = decode_seq_arm(&data, arm, k).expect("seq");
            println!("cg seq {} bytes={} fold={:016x}", arm.name(), out.len(), fold64(&out));
        }
        _ => panic!("unknown cg mode {mode}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: driver <verify|front|stage|seq|pool|cg> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => {
            if let Err(e) = verify_all(Path::new(&args[2])) {
                eprintln!("[FAIL] {e}");
                std::process::exit(1);
            }
        }
        "front" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            bench_front(Path::new(&args[2]), rounds);
        }
        "front2" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            bench_front2(Path::new(&args[2]), rounds);
        }
        "front3" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            bench_front3(Path::new(&args[2]), rounds);
        }
        "front4" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            bench_front4(Path::new(&args[2]), rounds);
        }
        "stage" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            bench_stage(Path::new(&args[2]), rounds);
        }
        "seq" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            bench_seq(Path::new(&args[2]), rounds);
        }
        "pool" => {
            let threads = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
            let rounds = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(5);
            bench_pool(Path::new(&args[2]), threads, rounds);
        }
        "cg" => {
            run_callgrind(&args[2], &args[3], Path::new(&args[4]));
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}
