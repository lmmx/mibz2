//! fixed-trip-group-lookups: `Huff::decode_run` arms on captured blocks (harness from
//! `research/hot-loop-chain-huffman-harness` @ 2c2f5bb8cd, by way of #3971). Input: every `decode_runs` call of a
//! `mibz2::decode`, captured by `../capture.patch` (env `HLC_DUMP`). Arm A is the verbatim
//! production kernel; every other arm is checked against it before timing.
//!
//!   hlc-huff-screen ROUNDS ARMS DUMP...
#![allow(clippy::too_many_arguments)]
mod a;
mod census;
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
    /// per used table: its number, code lengths and production's pair and triple gates
    lens: Vec<(usize, Vec<u8>, bool, bool)>,
}

/// The code lengths of a captured table, from its canonical limits and permutation
fn lens_of(h: &Huff) -> Vec<u8> {
    let alpha = h.alpha as usize;
    let mut lens = vec![0u8; alpha];
    let (mut first, mut i) = (0i32, 0usize);
    for l in h.min_len as usize..=20 {
        let n = (h.limit[l] - first + 1) as usize;
        for &s in &h.perm[i..i + n] {
            lens[s as usize] = l as u8;
        }
        i += n;
        if i == alpha {
            break;
        }
        first = (h.limit[l] + 1) << 1;
    }
    lens
}

/// The chance, in 1/1024, that two codes drawn from the code's own `2^-l` model pass 10 bits
#[inline]
fn overflow(lens: &[u8]) -> u32 {
    let mut p = [0u32; 24]; // mass of each length, in 2^-20
    for &l in lens {
        p[l as usize] += 1 << (20 - l);
    }
    let mut upto = [0u64; 11];
    for l in 1..=10 {
        upto[l] = upto[l - 1] + p[l] as u64;
    }
    let fit: u64 = (1..=9).map(|l| p[l] as u64 * upto[10 - l]).sum();
    1024 - (fit >> 30) as u32
}

/// Build `b`'s tables as the arm wants them: production's, or (`t` > 0) without triples and
/// marked fixed where the model's overflow is below `t`
fn build(b: &Block, tables: &mut [Huff; MAX_GROUPS], t: u32) {
    for (g, lens, pairs, triples) in &b.lens {
        let fixed = t > 0 && *pairs && overflow(lens) < t;
        tables[*g].build_into(lens, *pairs, *triples && !fixed);
        tables[*g].fixed = fixed;
    }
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
            lens: Vec::new(),
        });
        let b = out.last_mut().unwrap();
        let mut h = Huff::default();
        for g in (0..MAX_GROUPS).filter(|g| (used >> g) & 1 != 0) {
            let lens = lens_of(&b.tables[g]);
            let (p, t) = [(true, true), (true, false), (false, false)]
                .into_iter()
                .find(|&(p, t)| {
                    h.build_into(&lens, p, t);
                    h.lut == b.tables[g].lut && h.multi == b.tables[g].multi
                })
                .expect("a rebuilt table equals the captured one");
            b.lens.push((g, lens, p, t));
        }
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
        pub(crate) const ARMS: &[&str] = &[$($label,)*];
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
    "F" => fk::kernel,
    "G" => gk::kernel,
}

fn run_arm(arm: &str, b: &Block, chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut SymBuf) -> (Result<(), ErrorKind>, Reg) {
    // P: production with its table construction charged. F<t>: arm F with construction and
    // selection charged, fixed where the modelled overflow is below t/1024. b<t>: construction
    // alone (t = 0: production's).
    let Some((kind, t)) = arm.split_at_checked(1).and_then(|(k, t)| Some((k, t.parse::<u32>().ok()?))) else {
        return run_arm_gen(arm, b, chunk, patches, syms);
    };
    static mut SCRATCH: Option<Box<[Huff; MAX_GROUPS]>> = None;
    // (single-threaded harness: the one reference to the reused tables)
    let tables = unsafe { (*std::ptr::addr_of_mut!(SCRATCH)).get_or_insert_with(|| Box::new(std::array::from_fn(|_| Huff::default()))) };
    build(b, tables, t);
    match kind {
        "P" => unsafe { drivers::a::run(tables, &b.runs, b.r0, &b.data, chunk, patches, syms) },
        "F" => unsafe { drivers::fk::run(tables, &b.runs, b.r0, &b.data, chunk, patches, syms) },
        "G" => unsafe { drivers::gk::run(tables, &b.runs, b.r0, &b.data, chunk, patches, syms) },
        _ => (Ok(()), b.r0),
    }
}

/// Same bit position and the same next bits (the live bits both hold), whatever the refill
/// schedule (V7's exactness test)
fn same_bits(x: &Reg, y: &Reg) -> bool {
    let n = x.live.min(y.live);
    // (a captured block starts at position 0 with bits already live: positions may wrap)
    let at = |r: &Reg| (r.pos as u64 * 8).wrapping_sub(r.live as u64);
    at(x) == at(y) && (n == 0 || (x.buf >> (64 - n)) == (y.buf >> (64 - n)))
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
        assert!(ARMS.contains(a) || a[1..].parse::<u32>().is_ok(), "unknown arm {a}");
    }
    let mut corpora: Vec<(String, Vec<Block>)> = Vec::new();
    for p in &args[3..] {
        let mut v = Vec::new();
        load(p, &mut v);
        // HRE_PARITY=0|1: only the even- or odd-numbered blocks (held-out split)
        if let Some(q) = std::env::var("HRE_PARITY").ok().and_then(|q| q.parse::<usize>().ok()) {
            let mut i = 0;
            v.retain(|_| {
                i += 1;
                (i - 1) % 2 == q
            });
        }
        corpora.push((p.clone(), v));
    }
    let mut chunk = Box::new([0u8; CHUNK_LEN]);
    let mut patches = Box::<Patches>::default();
    let mut syms = SymBuf::default();
    syms.bytes.reserve(1 << 20);


    if std::env::var_os("FT_CENSUS").is_some() {
        for (name, blocks) in &corpora {
            for (bi, b) in blocks.iter().enumerate() {
                syms.bytes.clear();
                syms.pos256.clear();
                run_arm("A", b, &mut chunk, &mut patches, &mut syms);
                census::block(name, bi, &b.runs, &b.tables[..], &syms.bytes, &syms.pos256);
            }
        }
        return;
    }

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
        for arm in arms.iter().filter(|a| !a.starts_with('b')) {
            for (b, (rs, rres, rr)) in blocks.iter().zip(&ref_out) {
                syms.bytes.clear();
                syms.pos256.clear();
                let (res, r) = run_arm(arm, b, &mut chunk, &mut patches, &mut syms);
                let reg_ok = if arm.starts_with(['F', 'G', 'P']) { same_bits(&r, rr) } else { same_reg(&r, rr) };
                assert!(
                    syms == *rs && res == *rres && reg_ok,
                    "{name}: arm {arm} NOT EXACT"
                );
            }
        }
        eprintln!("{name}: {} blocks, {n_syms} symbols; exact: {}", blocks.len(), arms.join(","));
    }

    // HRE_FUZZ=N: N truncated, corrupted or selector-swapped copies of each corpus's blocks; every
    // arm must give A's result and bit position, and A's symbols where the block completes
    if let Some(cases) = std::env::var("HRE_FUZZ").ok().and_then(|n| n.parse::<usize>().ok()) {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as usize % n.max(1)
        };
        for (name, blocks) in corpora.iter_mut() {
            let mut kinds = std::collections::BTreeMap::<String, usize>::new();
            for case in 0..cases {
                let bi = rnd(blocks.len());
                let b = &mut blocks[bi];
                let (data, runs) = (b.data.clone(), b.runs.clone());
                let used = b.end.pos.min(b.data.len());
                match case % 4 {
                    0 => b.data.truncate(rnd(used + 12)),
                    1 => {
                        for _ in 0..1 + rnd(4) {
                            let i = rnd(used);
                            b.data[i] ^= 1 << rnd(8);
                        }
                    }
                    2 => {
                        let (i, j) = (rnd(b.runs.len()), rnd(b.runs.len()));
                        let g = b.runs[j].0;
                        b.runs[i].0 = g;
                    }
                    _ => {
                        let n = 1 + rnd(b.runs.len());
                        b.runs.truncate(n); // the block's end is never reached
                        b.data.truncate(used.saturating_sub(rnd(64)));
                    }
                }
                syms.bytes.clear();
                syms.pos256.clear();
                let (ra, rega) = run_arm("A", b, &mut chunk, &mut patches, &mut syms);
                let want = syms.clone();
                *kinds.entry(format!("{ra:?}")).or_default() += 1;
                for arm in arms.iter().filter(|a| **a != "A") {
                    syms.bytes.clear();
                    syms.pos256.clear();
                    let (r, reg) = run_arm(arm, b, &mut chunk, &mut patches, &mut syms);
                    assert!(r == ra && same_bits(&reg, &rega), "{name} case {case}: {arm} {r:?} against {ra:?}");
                    assert!(ra.is_err() || syms == want, "{name} case {case}: {arm} symbols");
                }
                b.data = data;
                b.runs = runs;
            }
            println!("{name}: {cases} malformed cases agree: {kinds:?}");
        }
        return;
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
        let base = arms.iter().position(|&a| a == "P0").or(arms.iter().position(|&a| a == "A")).expect("A is the baseline");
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
