//! hot-loop-chain-huffman: critical-path screen of `Huff::decode_run` on a copied kernel.
//!
//! Input: every `decode_runs` call (one a block) of a single-threaded `mibz2::decode`, captured
//! by the throwaway patch `../capture.patch` (env `HLC_DUMP`): the block's coalesced selector
//! runs, its used `Huff` tables bit for bit, the reader state and the input bytes it reads.
//! Arm A is the verbatim `Huff::decode_run` (src/huff.rs at a3dff72abe) driven by a verbatim
//! `decode_runs_inner` under the same BMI2 `target_feature` wrapper as src/block.rs. Every
//! other arm is checked exact against A (symbols, `256` positions, end reader state and
//! result) on every block before it is timed.
//!
//!   hlc-huff-screen ROUNDS ARMS DUMP...
#![allow(clippy::too_many_arguments)]
mod a;
mod sink;
mod variants;

use a::bits::Reg;
use a::huff::{Huff, Patches, SymSink, CHUNK_LEN, GROUP};
use a::ErrorKind;
use sink::SymBuf;
use std::time::Instant;

pub(crate) const MAX_GROUPS: usize = 6;

pub(crate) struct Block {
    runs: Vec<(u8, u16)>,
    tables: Box<[Huff; MAX_GROUPS]>,
    r0: Reg,
    data: Vec<u8>,
    end: Reg,
    ok: bool,
}

fn load(path: &str, out: &mut Vec<Block>) {
    let d = std::fs::read(path).unwrap();
    let mut i = 0usize;
    macro_rules! rd {
        ($t:ty) => {{
            let n = std::mem::size_of::<$t>();
            let v = <$t>::from_le_bytes(d[i..i + n].try_into().unwrap());
            i += n;
            v
        }};
    }
    while i < d.len() {
        assert_eq!(&d[i..i + 4], b"HLC1");
        i += 4;
        let n_runs = rd!(u32) as usize;
        let mut runs = Vec::with_capacity(n_runs);
        for _ in 0..n_runs {
            let g = d[i];
            i += 1;
            runs.push((g, rd!(u16)));
        }
        let used = d[i];
        i += 1;
        let mut tables: Box<[Huff; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| Huff::default()));
        for (g, t) in tables.iter_mut().enumerate() {
            if (used >> g) & 1 != 0 {
                *t = Huff::from_dump(&d, &mut i);
            }
        }
        let buf = rd!(u64);
        let live = rd!(u32);
        let orig_len = rd!(u64) as usize;
        let dumped = rd!(u64) as usize;
        // the decode reads nothing past `dumped` (its end position plus 64); the rest of the
        // window only decides `decode_runs_inner`'s `take` split, whose largest need is
        // 18002 * 125 + 16 bytes, so zeros up to that bound reproduce every decision
        let len = orig_len.min(dumped + 18_002 * 125 + 64);
        let mut data = vec![0u8; len];
        data[..dumped].copy_from_slice(&d[i..i + dumped]);
        i += dumped;
        let epos = rd!(u64) as usize;
        let ebuf = rd!(u64);
        let elive = rd!(u32);
        let ok = d[i] != 0;
        i += 1;
        out.push(Block {
            runs,
            tables,
            r0: Reg { pos: 0, buf, live },
            data,
            end: Reg { pos: epos, buf: ebuf, live: elive },
            ok,
        });
    }
}

/// The kernel interface every arm implements (`Huff::decode_run`'s signature, free).
pub(crate) type Kernel<S> = fn(
    &Huff,
    &mut Reg,
    &[u8],
    &mut [u8; CHUNK_LEN],
    &mut Patches,
    &mut usize,
    &mut S,
    usize,
) -> Result<bool, ErrorKind>;

/// `decode_runs_inner` + `decode_runs_bmi2`, verbatim from src/block.rs at a3dff72abe, with
/// `t.decode_run(..)` replaced by the arm's kernel (inlined, as `decode_run` is).
macro_rules! driver {
    ($name:ident, $kernel:path) => {
        #[inline(always)]
        fn $name<S: SymSink>(
            tables: &[Huff; MAX_GROUPS],
            runs: &[(u8, u16)],
            mut r: Reg,
            data: &[u8],
            chunk: &mut [u8; CHUNK_LEN],
            patches: &mut Patches,
            syms: &mut S,
        ) -> (Result<(), ErrorKind>, Reg) {
            let data_len = data.len();
            let mut ck = 0usize;
            patches.clear();
            for &(g, n) in runs {
                let mut rem = n as usize;
                let t = &tables[g as usize];
                while rem > 0 {
                    let need = rem * 125 + 16;
                    let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                        (rem, false)
                    } else {
                        let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                        if safe_m >= 1 {
                            (safe_m, false)
                        } else {
                            (1, true)
                        }
                    };
                    match $kernel(t, &mut r, data, chunk, patches, &mut ck, syms, take * GROUP) {
                        Ok(true) => return (Ok(()), r),
                        Ok(false) => {}
                        Err(err) => return (Err(err), r),
                    }
                    if check_overran && r.pos > data_len && r.overran(data) {
                        return (Err(ErrorKind::Truncated), r);
                    }
                    rem -= take;
                }
            }
            (Err(ErrorKind::SelectorOverrun), r)
        }
    };
}

macro_rules! arms {
    ($( $label:literal => $modname:ident :: $kernel:ident ),* $(,)?) => {
        mod drivers {
            use super::*;
            $(
                pub mod $modname {
                    use super::*;
                    driver!(inner, crate::variants::$modname::$kernel);
                    #[target_feature(enable = "bmi2")]
                    #[inline(never)]
                    pub unsafe fn run(
                        tables: &[Huff; MAX_GROUPS],
                        runs: &[(u8, u16)],
                        r: Reg,
                        data: &[u8],
                        chunk: &mut [u8; CHUNK_LEN],
                        patches: &mut Patches,
                        syms: &mut SymBuf,
                    ) -> (Result<(), ErrorKind>, Reg) {
                        inner(tables, runs, r, data, chunk, patches, syms)
                    }
                }
            )*
        }
        pub(crate) const ARMS: &[&str] = &[$($label,)* "V7", "V8", "V9"];
        fn run_arm_gen(arm: &str, b: &Block, chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut SymBuf) -> (Result<(), ErrorKind>, Reg) {
            match arm {
                $($label => unsafe { drivers::$modname::run(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms) },)*
                _ => panic!("unknown arm {arm}"),
            }
        }
    };
}

arms! {
    "A" => a::kernel,
    "V1" => v1::kernel,
    "V2" => v2::kernel,
    "V3" => v3::kernel,
    "V4" => v4::kernel,
    "V5" => v5::kernel,
    "V6" => v6::kernel,
}

/// V7: the whole-block pipeline, A's driver where it declines (overrun reachable)
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn v7_run(
    b: &Block,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    match variants::v7::run_block(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms) {
        Some(out) => out,
        None => drivers::a::run(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms),
    }
}

/// V8: as V7, boundary inline
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn v8_run(
    b: &Block,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    match variants::v8::run_block(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms) {
        Some(out) => out,
        None => drivers::a::run(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms),
    }
}

/// V9: as V8, boundary test per batch
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn v9_run(
    b: &Block,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    match variants::v9::run_block(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms) {
        Some(out) => out,
        None => drivers::a::run(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms),
    }
}

fn run_arm(arm: &str, b: &Block, chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut SymBuf) -> (Result<(), ErrorKind>, Reg) {
    if arm == "V9" {
        return unsafe { v9_run(b, chunk, patches, syms) };
    }
    if arm == "V8" {
        return unsafe { v8_run(b, chunk, patches, syms) };
    }
    if arm == "V7" {
        return unsafe { v7_run(b, chunk, patches, syms) };
    }
    run_arm_gen(arm, b, chunk, patches, syms)
}

/// Same bit position and the same next bits (the live bits both hold), whatever the refill
/// schedule (V7's exactness test)
fn same_bits(x: &Reg, y: &Reg) -> bool {
    let n = x.live.min(y.live);
    x.bit_pos() == y.bit_pos() && (n == 0 || (x.buf >> (64 - n)) == (y.buf >> (64 - n)))
}

fn same_reg(x: &Reg, y: &Reg) -> bool {
    x.pos == y.pos && x.buf == y.buf && x.live == y.live
}

fn main() {
    assert!(std::is_x86_feature_detected!("bmi2"));
    let args: Vec<String> = std::env::args().collect();
    let rounds: usize = args[1].parse().unwrap();
    let arms: Vec<&str> = args[2].split(',').collect();
    for a in &arms {
        assert!(ARMS.contains(a), "unknown arm {a}");
    }
    let mut corpora: Vec<(String, Vec<Block>)> = Vec::new();
    for p in &args[3..] {
        let mut v = Vec::new();
        load(p, &mut v);
        corpora.push((p.clone(), v));
    }
    let mut chunk = Box::new([0u8; CHUNK_LEN]);
    let mut patches = Box::<Patches>::default();
    let mut syms = SymBuf::default();
    syms.bytes.reserve(1 << 20);

    // exactness: A against the capture's end state, every arm against A, every block
    for (name, blocks) in &corpora {
        let mut n_syms = 0usize;
        let mut ref_out: Vec<(SymBuf, Result<(), ErrorKind>, Reg)> = Vec::new();
        for b in blocks {
            syms.bytes.clear();
            syms.pos256.clear();
            let (res, r) = run_arm("A", b, &mut chunk, &mut patches, &mut syms);
            assert!(same_reg(&r, &b.end) && res.is_ok() == b.ok, "{name}: A differs from the capture");
            n_syms += syms.bytes.len();
            ref_out.push((syms.clone(), res, r));
        }
        for arm in &arms {
            for (b, (rs, rres, rr)) in blocks.iter().zip(&ref_out) {
                syms.bytes.clear();
                syms.pos256.clear();
                let (res, r) = run_arm(arm, b, &mut chunk, &mut patches, &mut syms);
                let reg_ok = if matches!(*arm, "V7" | "V8" | "V9") { same_bits(&r, rr) } else { same_reg(&r, rr) };
                assert!(
                    syms == *rs && res == *rres && reg_ok,
                    "{name}: arm {arm} NOT EXACT"
                );
            }
        }
        eprintln!("{name}: {} blocks, {n_syms} symbols; exact: {}", blocks.len(), arms.join(","));
    }

    // HLC_PERBLOCK=ARM: per-block minimum of 9 repetitions, for the cost model
    if let Ok(arm) = std::env::var("HLC_PERBLOCK") {
        println!("corpus\tblock\truns\tcalls_ge\tsymbols\tmin_ns");
        for (name, blocks) in &corpora {
            for (bi, b) in blocks.iter().enumerate() {
                let mut best = f64::INFINITY;
                let mut n = 0;
                for _ in 0..9 {
                    syms.bytes.clear();
                    syms.pos256.clear();
                    let t0 = Instant::now();
                    let out = run_arm(&arm, b, &mut chunk, &mut patches, &mut syms);
                    let dt = t0.elapsed().as_nanos() as f64;
                    std::hint::black_box(&out);
                    best = best.min(dt);
                    n = syms.bytes.len();
                }
                println!("{name}\t{bi}\t{}\t{}\t{n}\t{best:.0}", b.runs.len(), b.runs.iter().map(|r| r.1 as usize).sum::<usize>());
            }
        }
        return;
    }

    // paired timing: each round runs every arm once over every block of a corpus, in an order
    // rotated by the round; a round's ratio is arm / A
    for (name, blocks) in &corpora {
        let mut t: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        for round in 0..rounds + 1 {
            let n = arms.len();
            for k in 0..n {
                let ai = (k + round) % n;
                let t0 = Instant::now();
                for b in blocks {
                    syms.bytes.clear();
                    syms.pos256.clear();
                    let out = run_arm(arms[ai], b, &mut chunk, &mut patches, &mut syms);
                    std::hint::black_box(&out);
                }
                let dt = t0.elapsed().as_secs_f64() * 1e3;
                if round > 0 {
                    t[ai].push(dt); // round 0 warms up
                }
            }
        }
        if rounds == 0 {
            continue; // a profiling run: the warm-up only
        }
        let med = |v: &mut Vec<f64>| {
            v.sort_by(|x, y| x.partial_cmp(y).unwrap());
            v[v.len() / 2]
        };
        let base = arms.iter().position(|&a| a == "A").expect("A is the baseline");
        println!("## {name} ({} blocks, {rounds} rounds)", blocks.len());
        println!("arm\tmedian_ms\tpaired_vs_A\tmin\tmax");
        for i in 0..arms.len() {
            let mut ratios: Vec<f64> = t[i].iter().zip(&t[base]).map(|(x, y)| x / y).collect();
            let lo = ratios.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = ratios.iter().cloned().fold(0.0, f64::max);
            let mut ti = t[i].clone();
            println!("{}\t{:.3}\t{:.4}\t{:.3}\t{:.3}", arms[i], med(&mut ti), med(&mut ratios), lo, hi);
        }
    }
}
