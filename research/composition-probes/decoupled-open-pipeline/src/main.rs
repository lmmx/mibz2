#![forbid(unsafe_code)]

mod open;

use mibz2::block::Symbols;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::crc::crc32;
use mibz2::rle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use open::decoupled::DecoupledArena;
use open::{A6aMode, A6bMode, BuiltBlock, FullConfig, Kernel, WalkMode};
use std::env;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Steal-free thread CPU time in nanoseconds via `/proc/thread-self/schedstat` field 0.
fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split_whitespace()
        .next()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

/// Exact production `OpenCells` admission predicate (mirrors `src/open.rs:961-1037`).
fn prod_open_admits(records: &[u16], n: usize, p: u32) -> bool {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        return false;
    }
    let r = records.len();
    if r * 64 < n || r * 100 >= n * 21 {
        return false;
    }
    if r * 10 < n {
        return true;
    }
    let cap_m = 256_000u32.min((n as u64 * 27 / 100) as u32);
    let mut pos = 0u32;
    let mut i = 0usize;
    let mut m = 0u32;
    let mut ns = 0usize;
    while i < r {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < r && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        let end = pos + w;
        if w > 16 && (pos..end).contains(&p) {
            if pos < p {
                ns += 1;
            }
            m += 1;
            if p + 1 < end {
                ns += 1;
            }
        } else if w <= 16 {
            m += w;
        } else {
            ns += 1;
        }
        pos = end;
    }
    m <= cap_m && ns <= 16_384
}

struct BlockInput {
    index: usize,
    n: usize,
    p: u32,
    symbols: Symbols,
    records: Vec<u16>,
    bwt_hash: u64,
    rle_hash: u64,
    rle_len: usize,
    rle_crc: u32,
}

fn load_blocks(path: &str, open_only: bool, with_ref: bool) -> Vec<BlockInput> {
    let data = fs::read(path).expect("read bz2");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut seg = Segmented::default();
    let mut bwt_out = Vec::new();
    let mut rle_out = Vec::new();
    let mut blocks = Vec::new();
    let mut idx = 0usize;

    loop {
        match scanner.next(syms).expect("scan block") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut runs_obj = Runs::default();
                let n = runs::front(&symbols, &mut runs_obj, kernels).expect("runs::front");
                let p = symbols.orig_ptr;
                let admitted = prod_open_admits(runs_obj.records(), n, p);
                if !open_only || admitted {
                    let (bwt_hash, rle_hash, rle_len, rle_crc) = if with_ref {
                        bwt_out.clear();
                        seg.invert_runs(&runs_obj, n, p, &mut bwt_out, kernels);
                        assert_eq!(bwt_out.len(), n);
                        let bh = fnv1a(&bwt_out);
                        rle_out.clear();
                        rle::unrle(&bwt_out, &mut rle_out, kernels).expect("ref unrle");
                        let rc = crc32(&rle_out, kernels);
                        assert_eq!(rc, symbols.crc, "ref crc mismatch blk {idx}");
                        (bh, fnv1a(&rle_out), rle_out.len(), rc)
                    } else {
                        (0, 0, 0, symbols.crc)
                    };
                    let owned_syms = Symbols {
                        crc: symbols.crc,
                        orig_ptr: symbols.orig_ptr,
                        seq_to_unseq: symbols.seq_to_unseq,
                        syms: symbols.syms.clone(),
                        eob: symbols.eob,
                        max_len: symbols.max_len,
                    };
                    blocks.push(BlockInput {
                        index: idx,
                        n,
                        p,
                        symbols: owned_syms,
                        records: runs_obj.records().to_vec(),
                        bwt_hash,
                        rle_hash,
                        rle_len,
                        rle_crc,
                    });
                }
                syms = symbols.syms;
                idx += 1;
            }
        }
    }
    blocks
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WalkArm {
    W0Shipped,
    Wd8B64V1,
    Wd8B64V2,
    Wd8B128V1,
    Wd8B128V2,
    Wd10B64V2,
    Wd12B64V2,
    Wd12B128V1,
    Wd12B128V2,
    W0RleCrc,
    Wd8B64RleCrc,
}

impl WalkArm {
    fn from_name(s: &str) -> Option<Self> {
        match s {
            "w0" => Some(Self::W0Shipped),
            "wd8_b64_v1" => Some(Self::Wd8B64V1),
            "wd8_b64_v2" => Some(Self::Wd8B64V2),
            "wd8_b128_v1" => Some(Self::Wd8B128V1),
            "wd8_b128_v2" => Some(Self::Wd8B128V2),
            "wd10_b64_v2" => Some(Self::Wd10B64V2),
            "wd12_b64_v2" => Some(Self::Wd12B64V2),
            "wd12_b128_v1" => Some(Self::Wd12B128V1),
            "wd12_b128_v2" => Some(Self::Wd12B128V2),
            "w0_rle" => Some(Self::W0RleCrc),
            "wd8_b64_rle" => Some(Self::Wd8B64RleCrc),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::W0Shipped => "w0",
            Self::Wd8B64V1 => "wd8_b64_v1",
            Self::Wd8B64V2 => "wd8_b64_v2",
            Self::Wd8B128V1 => "wd8_b128_v1",
            Self::Wd8B128V2 => "wd8_b128_v2",
            Self::Wd10B64V2 => "wd10_b64_v2",
            Self::Wd12B64V2 => "wd12_b64_v2",
            Self::Wd12B128V1 => "wd12_b128_v1",
            Self::Wd12B128V2 => "wd12_b128_v2",
            Self::W0RleCrc => "w0_rle",
            Self::Wd8B64RleCrc => "wd8_b64_rle",
        }
    }

    fn is_rle(self) -> bool {
        matches!(self, Self::W0RleCrc | Self::Wd8B64RleCrc)
    }
}

#[derive(Clone, Copy, Debug)]
struct FullArm {
    name: &'static str,
    cfg: FullConfig,
}

const FULL_ARMS: &[FullArm] = &[
    FullArm {
        name: "p0_shipped",
        cfg: FullConfig {
            a6a: A6aMode::Shipped,
            a6b: A6bMode::Shipped,
            walk: WalkMode::Shipped4,
            limit: 16,
        },
    },
    FullArm {
        name: "p1_slot8_l16",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::Shipped,
            walk: WalkMode::Shipped4,
            limit: 16,
        },
    },
    FullArm {
        name: "p2_slot8_soa_l16",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Shipped4,
            limit: 16,
        },
    },
    FullArm {
        name: "p3_slot8_soa_d12_l16",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 16,
        },
    },
    FullArm {
        name: "p3_slot8_soa_d12v1_l16",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128V1,
            limit: 16,
        },
    },
    FullArm {
        name: "p4_slot8_soa_w0_l32",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Shipped4,
            limit: 32,
        },
    },
    FullArm {
        name: "p4_slot8_soa_d12_l24",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 24,
        },
    },
    FullArm {
        name: "p4_slot8_soa_d8_l32",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled8B128,
            limit: 32,
        },
    },
    FullArm {
        name: "p4_slot8_soa_d12_l32",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 32,
        },
    },
    FullArm {
        name: "p4_slot8_soa_d12v1_l32",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128V1,
            limit: 32,
        },
    },
    FullArm {
        name: "p4_slot8_soa_d12_l48",
        cfg: FullConfig {
            a6a: A6aMode::Slot8Records,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 48,
        },
    },
    FullArm {
        name: "p5_fused_soa_d12_l16",
        cfg: FullConfig {
            a6a: A6aMode::FusedU128Mtf,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 16,
        },
    },
    FullArm {
        name: "p5_fused_soa_d12_l24",
        cfg: FullConfig {
            a6a: A6aMode::FusedU128Mtf,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 24,
        },
    },
    FullArm {
        name: "p5_fused_soa_d8_l32",
        cfg: FullConfig {
            a6a: A6aMode::FusedU128Mtf,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled8B128,
            limit: 32,
        },
    },
    FullArm {
        name: "p5_fused_soa_d12_l32",
        cfg: FullConfig {
            a6a: A6aMode::FusedU128Mtf,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 32,
        },
    },
    FullArm {
        name: "p5_fused_soa_d12_l48",
        cfg: FullConfig {
            a6a: A6aMode::FusedU128Mtf,
            a6b: A6bMode::SoaUnpacked,
            walk: WalkMode::Decoupled12B128,
            limit: 48,
        },
    },
];

fn find_full_arm(name: &str) -> FullArm {
    *FULL_ARMS
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("unknown full arm: {name}"))
}

#[derive(Default)]
struct WalkArenas {
    shipped: Kernel,
    a2048: DecoupledArena<2048>,
    rle_out: Vec<u8>,
}

#[inline(never)]
fn run_walk_arm(
    arm: WalkArm,
    built: &mut [BuiltBlock],
    arenas: &mut WalkArenas,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> u64 {
    let mut acc = 0u64;
    for b in built.iter_mut() {
        match arm {
            WalkArm::W0Shipped => {
                arenas.shipped.walk_built_shipped(b, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd8B64V1 => {
                b.walk_decoupled::<8, 64, 32, 2048, false, false>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd8B64V2 => {
                b.walk_decoupled::<8, 64, 32, 2048, false, true>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd8B128V1 => {
                b.walk_decoupled::<8, 128, 32, 2048, false, false>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd8B128V2 => {
                b.walk_decoupled::<8, 128, 32, 2048, false, true>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd10B64V2 => {
                b.walk_decoupled::<10, 64, 32, 2048, false, true>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd12B64V2 => {
                b.walk_decoupled::<12, 64, 32, 2048, false, true>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd12B128V1 => {
                b.walk_decoupled::<12, 128, 32, 2048, false, false>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::Wd12B128V2 => {
                b.walk_decoupled::<12, 128, 32, 2048, false, true>(&mut arenas.a2048, out);
                acc ^= out.len() as u64 ^ u64::from(*out.first().unwrap_or(&0));
            }
            WalkArm::W0RleCrc => {
                arenas.shipped.walk_built_shipped(b, out);
                arenas.rle_out.clear();
                rle::unrle(out, &mut arenas.rle_out, kernels).unwrap();
                let c = crc32(&arenas.rle_out, kernels);
                acc ^= u64::from(c);
            }
            WalkArm::Wd8B64RleCrc => {
                let c = b
                    .walk_decoupled_rle_crc::<8, 64, 32, 2048, false>(
                        &mut arenas.a2048,
                        &mut arenas.rle_out,
                        kernels,
                    )
                    .unwrap();
                acc ^= u64::from(c);
            }
        }
    }
    black_box(acc)
}

/// Complete paid Open worker (`Symbols` -> `bwt_out` -> `rle_out` + `crc32`), charging EVERY stage.
#[inline(never)]
fn run_full_arm(
    cfg: FullConfig,
    blocks: &[BlockInput],
    kernel: &mut Kernel,
    runs_scratch: &mut Runs,
    bwt_out: &mut Vec<u8>,
    rle_out: &mut Vec<u8>,
    kernels: Kernels,
) -> u64 {
    let mut acc = 0u64;
    for blk in blocks {
        let n = kernel.run_full_bwt(&blk.symbols, blk.n, runs_scratch, cfg, kernels, bwt_out);
        rle_out.clear();
        rle::unrle(&bwt_out[..n], rle_out, kernels).unwrap();
        let c = crc32(rle_out, kernels);
        acc ^= u64::from(c);
    }
    black_box(acc)
}

fn thrash_l3(buf: &mut [u8]) {
    let mut sum = 0u8;
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        sum ^= buf[i];
        i += 64;
    }
    black_box(sum);
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage: decoupled-open-pipeline <verify|bench-walk|cg-walk|verify-full|bench-full|cg-full> <bz2> [opts]"
        );
        std::process::exit(1);
    }
    let cmd = args[1].as_str();
    let bz2_path = &args[2];
    let mut open_only = true;
    let mut limit = 16u32;
    let mut rounds = 9usize;
    let mut cold = false;
    let mut arm_names: Vec<String> = Vec::new();
    let mut i = 3usize;
    while i < args.len() {
        match args[i].as_str() {
            "--all" => open_only = false,
            "--open-only" => open_only = true,
            "--cold" => cold = true,
            "--limit" => {
                i += 1;
                limit = args[i].parse().expect("limit");
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("rounds");
            }
            other => arm_names.push(other.to_string()),
        }
        i += 1;
    }

    let need_ref = matches!(cmd, "verify" | "verify-full");
    let blocks = load_blocks(bz2_path, open_only, need_ref);
    let total_bytes: usize = blocks.iter().map(|b| b.n).sum();
    let kernels = Kernels::detect();

    match cmd {
        "verify" | "bench-walk" | "cg-walk" => {
            let mut k = Kernel::default();
            let mut scratch = Vec::with_capacity(900_032);
            let mut built: Vec<BuiltBlock> = blocks
                .iter()
                .map(|b| k.construct_only(&b.records, b.n, b.p, limit, &mut scratch))
                .collect();
            let total_m: usize = built.iter().map(|b| b.edges.len()).sum();
            eprintln!(
                "Loaded {} blocks (open_only={}, limit={}, total_bytes={}, total_m={})",
                blocks.len(),
                open_only,
                limit,
                total_bytes,
                total_m
            );
            let mut arenas = WalkArenas::default();
            let mut out = Vec::with_capacity(900_032);
            if cmd == "verify" {
                let arms = [
                    WalkArm::W0Shipped,
                    WalkArm::Wd8B64V1,
                    WalkArm::Wd8B64V2,
                    WalkArm::Wd8B128V1,
                    WalkArm::Wd8B128V2,
                    WalkArm::Wd10B64V2,
                    WalkArm::Wd12B64V2,
                    WalkArm::Wd12B128V1,
                    WalkArm::Wd12B128V2,
                    WalkArm::W0RleCrc,
                    WalkArm::Wd8B64RleCrc,
                ];
                let mut checks = 0usize;
                for arm in arms {
                    for (bi, (inp, blk)) in blocks.iter().zip(built.iter_mut()).enumerate() {
                        if arm.is_rle() {
                            let got_crc = match arm {
                                WalkArm::W0RleCrc => {
                                    arenas.shipped.walk_built_shipped(blk, &mut out);
                                    arenas.rle_out.clear();
                                    rle::unrle(&out, &mut arenas.rle_out, kernels).unwrap();
                                    crc32(&arenas.rle_out, kernels)
                                }
                                WalkArm::Wd8B64RleCrc => blk
                                    .walk_decoupled_rle_crc::<8, 64, 32, 2048, false>(
                                        &mut arenas.a2048,
                                        &mut arenas.rle_out,
                                        kernels,
                                    )
                                    .unwrap(),
                                _ => unreachable!(),
                            };
                            assert_eq!(
                                arenas.rle_out.len(),
                                inp.rle_len,
                                "{} len blk {bi}",
                                arm.name()
                            );
                            assert_eq!(
                                fnv1a(&arenas.rle_out),
                                inp.rle_hash,
                                "{} hash blk {bi}",
                                arm.name()
                            );
                            assert_eq!(got_crc, inp.rle_crc, "{} crc blk {bi}", arm.name());
                        } else {
                            match arm {
                                WalkArm::W0Shipped => {
                                    arenas.shipped.walk_built_shipped(blk, &mut out)
                                }
                                WalkArm::Wd8B64V1 => blk
                                    .walk_decoupled::<8, 64, 32, 2048, false, false>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd8B64V2 => blk
                                    .walk_decoupled::<8, 64, 32, 2048, false, true>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd8B128V1 => blk
                                    .walk_decoupled::<8, 128, 32, 2048, false, false>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd8B128V2 => blk
                                    .walk_decoupled::<8, 128, 32, 2048, false, true>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd10B64V2 => blk
                                    .walk_decoupled::<10, 64, 32, 2048, false, true>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd12B64V2 => blk
                                    .walk_decoupled::<12, 64, 32, 2048, false, true>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd12B128V1 => blk
                                    .walk_decoupled::<12, 128, 32, 2048, false, false>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                WalkArm::Wd12B128V2 => blk
                                    .walk_decoupled::<12, 128, 32, 2048, false, true>(
                                        &mut arenas.a2048,
                                        &mut out,
                                    ),
                                _ => unreachable!(),
                            }
                            assert_eq!(out.len(), inp.n, "{} len blk {bi}", arm.name());
                            assert_eq!(fnv1a(&out), inp.bwt_hash, "{} hash blk {bi}", arm.name());
                        }
                        checks += 1;
                    }
                }
                println!(
                    "VERIFY-WALK PASS: {checks} checks exact ({} blks x {} arms), a2048={} B (stage={} B)",
                    blocks.len(),
                    arms.len(),
                    arenas.a2048.arena_bytes(),
                    arenas.a2048.stage_bytes(),
                );
            } else if cmd == "cg-walk" {
                let arm = WalkArm::from_name(arm_names.first().map(|s| s.as_str()).unwrap_or("w0"))
                    .expect("unknown arm");
                let acc = run_walk_arm(arm, &mut built, &mut arenas, &mut out, kernels);
                println!("cg-walk arm={} limit={} acc={:#x}", arm.name(), limit, acc);
            } else {
                let arms: Vec<WalkArm> = if arm_names.is_empty() {
                    vec![
                        WalkArm::W0Shipped,
                        WalkArm::Wd8B64V1,
                        WalkArm::Wd8B64V2,
                        WalkArm::Wd8B128V1,
                        WalkArm::Wd8B128V2,
                        WalkArm::Wd10B64V2,
                        WalkArm::Wd12B64V2,
                        WalkArm::Wd12B128V1,
                        WalkArm::Wd12B128V2,
                    ]
                } else {
                    arm_names
                        .iter()
                        .map(|n| WalkArm::from_name(n).unwrap_or_else(|| panic!("unknown arm {n}")))
                        .collect()
                };
                let mut thrash = if cold {
                    vec![0u8; 64 * 1024 * 1024]
                } else {
                    Vec::new()
                };
                for &arm in &arms {
                    run_walk_arm(arm, &mut built, &mut arenas, &mut out, kernels);
                }
                let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
                let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
                for r in 0..rounds {
                    let order: Vec<usize> = if r % 2 == 0 {
                        (0..arms.len()).collect()
                    } else {
                        (0..arms.len()).rev().collect()
                    };
                    for idx in order {
                        if cold {
                            thrash_l3(&mut thrash);
                        }
                        let c0 = thread_cpu_ns();
                        let t0 = Instant::now();
                        run_walk_arm(arms[idx], &mut built, &mut arenas, &mut out, kernels);
                        let dt_wall = t0.elapsed().as_secs_f64() * 1e3;
                        let c1 = thread_cpu_ns();
                        let dt_cpu = (c1.saturating_sub(c0)) as f64 * 1e-6;
                        cpu_ms[idx].push(dt_cpu);
                        wall_ms[idx].push(dt_wall);
                    }
                }
                let base_cpu = median_f64(&cpu_ms[0]);
                let base_wall = median_f64(&wall_ms[0]);
                println!("arm\tlimit\tcache\trounds\tcpu_med_ms\tcpu_min\tcpu_max\tcpu_ratio\twall_med_ms\twall_min\twall_max\twall_ratio");
                for (idx, arm) in arms.iter().enumerate() {
                    let cm = median_f64(&cpu_ms[idx]);
                    let cmin = cpu_ms[idx].iter().copied().fold(f64::INFINITY, f64::min);
                    let cmax = cpu_ms[idx].iter().copied().fold(0.0, f64::max);
                    let wm = median_f64(&wall_ms[idx]);
                    let wmin = wall_ms[idx].iter().copied().fold(f64::INFINITY, f64::min);
                    let wmax = wall_ms[idx].iter().copied().fold(0.0, f64::max);
                    println!(
                        "{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.2}\t{:.2}\t{:.2}\t{:.4}",
                        arm.name(),
                        limit,
                        if cold { "COLD64M" } else { "WARM" },
                        rounds,
                        cm,
                        cmin,
                        cmax,
                        cm / base_cpu,
                        wm,
                        wmin,
                        wmax,
                        wm / base_wall,
                    );
                }
            }
        }
        "verify-full" => {
            eprintln!(
                "Loaded {} blocks (open_only={}, total_bytes={})",
                blocks.len(),
                open_only,
                total_bytes
            );
            let mut runs_scratch = Runs::default();
            let mut bwt_out = Vec::with_capacity(900_032);
            let mut rle_out = Vec::with_capacity(900_032);
            let mut checks = 0usize;
            for arm in FULL_ARMS {
                let mut kernel = Kernel::default();
                for (bi, blk) in blocks.iter().enumerate() {
                    let n = kernel.run_full_bwt(
                        &blk.symbols,
                        blk.n,
                        &mut runs_scratch,
                        arm.cfg,
                        kernels,
                        &mut bwt_out,
                    );
                    assert_eq!(n, blk.n, "{} n mismatch blk {}", arm.name, blk.index);
                    assert_eq!(
                        fnv1a(&bwt_out[..n]),
                        blk.bwt_hash,
                        "{} bwt hash blk {bi}",
                        arm.name
                    );
                    rle_out.clear();
                    rle::unrle(&bwt_out[..n], &mut rle_out, kernels).unwrap();
                    let c = crc32(&rle_out, kernels);
                    assert_eq!(rle_out.len(), blk.rle_len, "{} rle len blk {bi}", arm.name);
                    assert_eq!(
                        fnv1a(&rle_out),
                        blk.rle_hash,
                        "{} rle hash blk {bi}",
                        arm.name
                    );
                    assert_eq!(c, blk.rle_crc, "{} crc blk {bi}", arm.name);
                    checks += 1;
                }
                let (base_k, soa_k, arena_k) = kernel.memory_report();
                println!(
                    "MEM\t{}\tbase_kernel_B={}\tsoa_scratch_B={}\tarena2048_B={}",
                    arm.name, base_k, soa_k, arena_k
                );
            }
            println!(
                "VERIFY-FULL PASS: {checks} block-arm checks exact ({} blocks x {} arms)",
                blocks.len(),
                FULL_ARMS.len()
            );
        }
        "cg-full" => {
            let arm = find_full_arm(
                arm_names
                    .first()
                    .map(|s| s.as_str())
                    .unwrap_or("p0_shipped"),
            );
            let mut kernel = Kernel::default();
            let mut runs_scratch = Runs::default();
            let mut bwt_out = Vec::with_capacity(900_032);
            let mut rle_out = Vec::with_capacity(900_032);
            let acc = run_full_arm(
                arm.cfg,
                &blocks,
                &mut kernel,
                &mut runs_scratch,
                &mut bwt_out,
                &mut rle_out,
                kernels,
            );
            println!(
                "cg-full arm={} blocks={} bytes={} acc={:#x}",
                arm.name,
                blocks.len(),
                total_bytes,
                acc
            );
        }
        "bench-full" => {
            eprintln!(
                "Loaded {} blocks (open_only={}, total_bytes={})",
                blocks.len(),
                open_only,
                total_bytes
            );
            let arms: Vec<FullArm> = if arm_names.is_empty() {
                FULL_ARMS.to_vec()
            } else {
                arm_names.iter().map(|n| find_full_arm(n)).collect()
            };
            let mut thrash = if cold {
                vec![0u8; 64 * 1024 * 1024]
            } else {
                Vec::new()
            };
            let mut kernels_vec: Vec<Kernel> = arms.iter().map(|_| Kernel::default()).collect();
            let mut runs_scratch = Runs::default();
            let mut bwt_out = Vec::with_capacity(900_032);
            let mut rle_out = Vec::with_capacity(900_032);
            // 1 warmup round
            for (idx, arm) in arms.iter().enumerate() {
                run_full_arm(
                    arm.cfg,
                    &blocks,
                    &mut kernels_vec[idx],
                    &mut runs_scratch,
                    &mut bwt_out,
                    &mut rle_out,
                    kernels,
                );
            }
            let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            for r in 0..rounds {
                let order: Vec<usize> = if r % 2 == 0 {
                    (0..arms.len()).collect()
                } else {
                    (0..arms.len()).rev().collect()
                };
                for idx in order {
                    if cold {
                        thrash_l3(&mut thrash);
                    }
                    let c0 = thread_cpu_ns();
                    let t0 = Instant::now();
                    run_full_arm(
                        arms[idx].cfg,
                        &blocks,
                        &mut kernels_vec[idx],
                        &mut runs_scratch,
                        &mut bwt_out,
                        &mut rle_out,
                        kernels,
                    );
                    let dt_wall = t0.elapsed().as_secs_f64() * 1e3;
                    let c1 = thread_cpu_ns();
                    let dt_cpu = (c1.saturating_sub(c0)) as f64 * 1e-6;
                    cpu_ms[idx].push(dt_cpu);
                    wall_ms[idx].push(dt_wall);
                }
            }
            let base_cpu = median_f64(&cpu_ms[0]);
            let base_wall = median_f64(&wall_ms[0]);
            println!("arm\tcache\trounds\tcpu_med_ms\tcpu_min\tcpu_max\tcpu_ratio\twall_med_ms\twall_min\twall_max\twall_ratio");
            for (idx, arm) in arms.iter().enumerate() {
                let cm = median_f64(&cpu_ms[idx]);
                let cmin = cpu_ms[idx].iter().copied().fold(f64::INFINITY, f64::min);
                let cmax = cpu_ms[idx].iter().copied().fold(0.0, f64::max);
                let wm = median_f64(&wall_ms[idx]);
                let wmin = wall_ms[idx].iter().copied().fold(f64::INFINITY, f64::min);
                let wmax = wall_ms[idx].iter().copied().fold(0.0, f64::max);
                println!(
                    "{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.2}\t{:.2}\t{:.2}\t{:.4}",
                    arm.name,
                    if cold { "COLD64M" } else { "WARM" },
                    rounds,
                    cm,
                    cmin,
                    cmax,
                    cm / base_cpu,
                    wm,
                    wmin,
                    wmax,
                    wm / base_wall,
                );
            }
        }
        other => panic!("unknown command {other}"),
    }
}
