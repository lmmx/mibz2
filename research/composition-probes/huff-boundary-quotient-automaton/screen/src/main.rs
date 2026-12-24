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
mod auto;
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
                let mut au = Box::<auto::Auto>::default();
                au.build(t);
                t.au = au;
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
        // the capture starts at the reader's next byte; the bits it already holds go back in
        // front of it, as in the real input
        let mut data = vec![0u8; len + 8];
        if live > 0 {
            data[..8].copy_from_slice(&(buf >> (64 - live)).to_be_bytes());
        }
        data[8..8 + dumped].copy_from_slice(&d[i..i + dumped]);
        i += dumped;
        let epos = rd!(u64) as usize;
        let ebuf = rd!(u64);
        let elive = rd!(u32);
        let ok = d[i] != 0;
        i += 1;
        out.push(Block {
            runs,
            tables,
            r0: Reg { pos: 8, buf, live },
            data,
            end: Reg { pos: epos + 8, buf: ebuf, live: elive },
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
    "B23" => b23::kernel,
    "B34" => b34::kernel,
    "B45" => b45::kernel,
    "B46" => b46::kernel,
    "S34" => s34::kernel,
    "O23" => o23::kernel,
    "O34" => o34::kernel,
    "O35" => o35::kernel,
    "O46" => o46::kernel,
    "O56" => o56::kernel,
}

fn run_arm(arm: &str, b: &Block, chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut SymBuf) -> (Result<(), ErrorKind>, Reg) {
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
    // SYN=maxlen [SYNMIN=minlen] [SYNRUNS=1]: redraw every block's symbols from its own tables as
    // codewords of at most `maxlen` bits at their dyadic rates. By default one endless run of the
    // first table (the cell loop alone); with SYNRUNS the block's real runs and tables. Blocks
    // using a table the automaton does not take, or a shorter code than `minlen`, are left out.
    if let Some(ml) = std::env::var("SYN").ok().and_then(|x| x.parse::<u32>().ok()) {
        let mn = std::env::var("SYNMIN").map_or(1, |x| x.parse::<u32>().unwrap());
        let real_runs = std::env::var_os("SYNRUNS").is_some();
        let mut z = 0x9e3779b97f4a7c15u64;
        let mut rnd = || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z };
        for (_, blocks) in corpora.iter_mut() {
            blocks.retain(|b| b.runs.iter().take(if real_runs { usize::MAX } else { 1 })
                .all(|r| { let t = &b.tables[r.0 as usize]; t.au.ok && t.min_len >= mn }));
            if !real_runs { blocks.truncate(40); }
            for b in blocks.iter_mut() {
                if !real_runs { b.runs = vec![(b.runs[0].0, 1000)]; }
                let (mut acc, mut nb) = (0u64, 0u32);
                let mut out = vec![0u8; 8];
                let code_of = |t: &Huff, w: u32, top: u32| (t.min_len..=top)
                    .find(|&q| (w >> (20 - q)) as i32 <= t.limit[q as usize]).map(|q| (q, w >> (20 - q)));
                for (ri, &(g, n)) in b.runs.iter().enumerate() {
                    let t = &b.tables[g as usize];
                    let n = n as usize * 50;
                    for k in 0..n {
                        let end = ri + 1 == b.runs.len() && k + 1 == n;
                        let (l, w) = if end {
                            // the end symbol, wherever its codeword is
                            (0..1u32 << 20).find_map(|w| code_of(t, w, 20).filter(|&(l, c)| t.symbol(l, c as i32) == Some(t.eob))).unwrap()
                        } else {
                            loop {
                                if let Some((l, c)) = code_of(t, (rnd() >> 44) as u32, ml) {
                                    if t.symbol(l, c as i32).is_some_and(|s| s != t.eob && s < 256) { break (l, c); }
                                }
                            }
                        };
                        acc = acc << l | w as u64;
                        nb += l;
                        while nb >= 8 { out.push((acc >> (nb - 8)) as u8); nb -= 8; }
                    }
                }
                out.push((acc << (8 - nb)) as u8);
                out.resize(out.len() + 2_300_000, 0);
                b.data = out;
                b.r0 = Reg { pos: 8, buf: 0, live: 0 };
                let mut c = Box::new([0u8; CHUNK_LEN]);
                let (res, r) = run_arm("A", b, &mut c, &mut Default::default(), &mut Default::default());
                b.data.truncate(r.pos + 200_000);
                b.end = r;
                b.ok = res.is_ok();
            }
            blocks.retain(|b| b.ok);
        }
    }
    // MUT=n: n truncated or bit-flipped blocks, every arm against A
    if let Some(n) = std::env::var("MUT").ok().and_then(|x| x.parse::<u64>().ok()) {
        let mut z = 0xd1b54a32d192ed03u64;
        let mut rnd = || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z };
        let (mut chunk, mut patches) = (Box::new([0u8; CHUNK_LEN]), Box::<Patches>::default());
        let mut errs = std::collections::BTreeMap::<String, usize>::new();
        for i in 0..n {
            let bl = &mut corpora[(i % args[3..].len() as u64) as usize].1;
            let k = rnd() as usize % bl.len();
            let b = &mut bl[k];
            let used = b.end.pos;
            let keep = b.data.clone();
            if i % 3 == 0 {
                b.data.truncate(8 + rnd() as usize % used);
            } else {
                for _ in 0..1 + rnd() % 4 {
                    let at = 8 + rnd() as usize % (used - 8);
                    b.data[at] ^= 1 << (rnd() % 8);
                }
                if i % 3 == 1 { b.data.truncate(used + rnd() as usize % 24); }
            }
            let mut want = SymBuf::default();
            let (w, wr) = run_arm("A", b, &mut chunk, &mut patches, &mut want);
            *errs.entry(format!("{w:?}")).or_default() += 1;
            for arm in &arms {
                let mut got = SymBuf::default();
                let (g, gr) = run_arm(arm, b, &mut chunk, &mut patches, &mut got);
                // on an error the staged chunk is dropped, and where the last flush fell depends
                // on the arm's batch size: compare what both flushed (callers discard it)
                let m = got.bytes.len().min(want.bytes.len());
                let same = if w.is_ok() { got == want } else {
                    got.bytes[..m] == want.bytes[..m]
                        && got.pos256.iter().filter(|&&p| (p as usize) < m).eq(want.pos256.iter().filter(|&&p| (p as usize) < m))
                };
                assert!(g == w && same && same_bits(&gr, &wr), "case {i}: {arm} differs: {g:?} {w:?} {} {} bits {} {}", got.bytes.len(), want.bytes.len(), gr.bit_pos(), wr.bit_pos());
            }
            b.data = keep;
        }
        println!("{n} damaged blocks: {} match A; {errs:?}", arms.join(","));
        return;
    }
    if std::env::var_os("CENSUS").is_some() {
        std::thread::scope(|s| { for (n, b) in &corpora { s.spawn(move || census::run(n, b)); } });
        return;
    }
    // STATS: a block's runs, symbols in automaton tables, cells, failed cells, trapped cells, times
    if std::env::var_os("STATS").is_some() {
        use std::sync::atomic::Ordering::Relaxed;
        let mut chunk = Box::new([0u8; CHUNK_LEN]);
        let mut patches = Box::<Patches>::default();
        for (_, blocks) in &corpora { for b in blocks {
            let mut syms = SymBuf::default();
            for c in &variants::b::CNT { c.store(0, Relaxed); }
            run_arm("S34", b, &mut chunk, &mut patches, &mut syms);
            let ok = b.runs.iter().filter(|r| b.tables[r.0 as usize].au.ok).map(|r| r.1 as usize).sum::<usize>();
            let all = b.runs.iter().map(|r| r.1 as usize).sum::<usize>();
            print!("{}\t{}\t{}\t{}", b.runs.len(), syms.bytes.len(), ok, all);
            for c in &variants::b::CNT[..3] { print!("\t{}", c.load(Relaxed)); }
            for arm in &arms {
                let mut best = f64::INFINITY;
                for _ in 0..12 {
                    syms.bytes.clear(); syms.pos256.clear();
                    let t0 = Instant::now();
                    run_arm(arm, b, &mut chunk, &mut patches, &mut syms);
                    best = best.min(t0.elapsed().as_nanos() as f64);
                }
                print!("\t{best:.0}");
            }
            println!();
        }}
        return;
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
                let reg_ok = if *arm != "A" { same_bits(&r, rr) } else { same_reg(&r, rr) };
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
