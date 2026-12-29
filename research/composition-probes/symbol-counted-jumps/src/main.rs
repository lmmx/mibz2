//! symbol-counted-jumps ROUNDS ARMS DUMP...   (see CONTRACT.md; dumps by the
//! hot-loop-chain-huffman capture patch)
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]
mod a;
mod jumps;
mod sink;

use a::bits::{Bits, Reg};
use a::huff::{Huff, Patches, SymSink, CHUNK_LEN, CNT_SH, EOB_FAST, GROUP, SYM1, SYM256};
use a::ErrorKind;
use jumps::{extend, Fill, Jumps, Steps, CAP, POISON};
use sink::SymBuf;
use std::time::Instant;

const MAX_GROUPS: usize = 6;

struct Block {
    runs: Vec<(u8, u16)>,
    tables: Box<[Huff; MAX_GROUPS]>,
    used: u8,
    r0: Reg,
    data: Vec<u8>,
    end: Reg,
    ok: bool,
    /// oracle receipts: each symbol's length; each root lookup's (bits, symbols)
    lens: Vec<u8>,
    looks: Vec<(u8, u8)>,
    /// each run's first bit, then the end
    starts: Vec<u32>,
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
            used,
            // the window starts at the reader's next byte, so keep the live bits in `buf`
            r0: Reg { pos: 0, buf, live },
            data,
            end: Reg { pos: epos, buf: ebuf, live: elive },
            ok,
            lens: Vec::new(),
            looks: Vec::new(),
            starts: Vec::new(),
        });
    }
}

/// `decode_runs_inner`, verbatim from src/block.rs, from run `from` on
#[inline(always)]
fn runs_from<S: SymSink>(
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
                if safe_m >= 1 { (safe_m, false) } else { (1, true) }
            };
            match t.decode_run(&mut r, data, chunk, patches, &mut ck, syms, take * GROUP) {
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

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn run_a(b: &Block, chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut SymBuf) -> (Result<(), ErrorKind>, Reg) {
    runs_from(&b.tables, &b.runs, b.r0, &b.data, chunk, patches, syms)
}

#[inline(always)]
unsafe fn window(d: *const u8, p: usize) -> u64 {
    u64::from_be((d.add(p >> 3) as *const u64).read_unaligned()) << (p & 7)
}

/// One symbol at bit `p`, any length: the symbol, or an error, and the next position
#[cold]
#[inline(never)]
fn slow(t: &Huff, data: &[u8], p: usize) -> (Result<u16, ErrorKind>, usize) {
    let mut br = Bits::at(data, p as u64);
    br.refill();
    let s = t.decode_slow(&mut br);
    (s, br.bit_pos() as usize)
}

/// Fill the receipts from a plain decode (untimed)
fn receipts(b: &mut Block) {
    let mut p = 0usize;
    'all: for &(g, n) in &b.runs {
        b.starts.push(p as u32);
        let t = &b.tables[g as usize];
        let mut rem = n as usize * GROUP;
        while rem > 0 {
            let e = t.lut[(unsafe { window(b.data.as_ptr(), p) } >> 54) as usize];
            let c = ((e >> CNT_SH) as usize).min(rem);
            let k = c.max(1);
            let p0 = p;
            for _ in 0..k {
                let (s, q) = slow(t, &b.data, p);
                b.lens.push((q - p) as u8);
                p = q;
                if s == Ok(t.eob) {
                    b.looks.push(((p - p0) as u8, 0));
                    break 'all;
                }
            }
            b.looks.push(((p - p0) as u8, k as u8));
            rem -= k;
        }
    }
    b.starts.push(p as u32);
}

/// O1: every symbol's position free
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn run_o1(b: &Block, syms: &mut SymBuf) {
    let d = b.data.as_ptr();
    let out = syms.bytes.as_mut_ptr();
    let mut p = 0usize;
    let mut k = 0usize;
    let n = b.lens.len() - 1; // the last is the end
    for &(g, m) in &b.runs {
        let t = &b.tables[g as usize];
        let stop = (k + m as usize * GROUP).min(n);
        while k < stop {
            let e = *t.lut.get_unchecked((window(d, p) >> 54) as usize);
            if e >> CNT_SH == 0 {
                one(t, b, p, k, syms, e);
            } else {
                *out.add(k) = (e >> SYM1) as u8;
            }
            p += *b.lens.get_unchecked(k) as usize;
            k += 1;
        }
    }
    syms.bytes.set_len(n);
}

#[cold]
#[inline(never)]
unsafe fn one(t: &Huff, b: &Block, p: usize, k: usize, syms: &mut SymBuf, _e: u32) {
    let s = slow(t, &b.data, p).0.unwrap();
    *syms.bytes.as_mut_ptr().add(k) = s.min(255) as u8;
    if s == 256 {
        syms.pos256.push(k as u32);
    }
}

/// O2: every root lookup's position and symbol count free
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn run_o2(b: &Block, syms: &mut SymBuf) {
    let d = b.data.as_ptr();
    let out = syms.bytes.as_mut_ptr();
    let mut p = 0usize;
    let mut k = 0usize;
    let mut l = b.looks.as_ptr();
    let n = b.lens.len() - 1;
    for &(g, m) in &b.runs {
        let t = &b.tables[g as usize];
        let stop = (k + m as usize * GROUP).min(n);
        while k < stop {
            let e = *t.lut.get_unchecked((window(d, p) >> 54) as usize);
            if e >> CNT_SH == 0 {
                one(t, b, p, k, syms, e);
            } else {
                (out.add(k) as *mut u32).write_unaligned(e >> SYM1);
            }
            let (bits, c) = *l;
            l = l.add(1);
            p += bits as usize;
            k += c as usize;
        }
    }
    syms.bytes.set_len(n);
}

struct State {
    j: Box<Jumps>,
}

/// P0 (`SPELL = false`): thresholds, jumps and the walk. P (`true`): the symbols too.
/// The last run (it holds the end), tables outside the representation and the input's last
/// bytes take arm A's kernel.
#[target_feature(enable = "avx2,bmi2")]
#[inline(never)]
unsafe fn run_p<const SPELL: bool>(
    b: &Block,
    st: &mut State,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    let mut steps = [Steps::default(); MAX_GROUPS];
    let mut all = true;
    for g in 0..MAX_GROUPS {
        if b.used >> g & 1 != 0 {
            steps[g] = Steps::new(&b.tables[g]);
            all &= steps[g].ok;
        }
    }
    let last = b.runs.len() - 1;
    // every run before the last whole inside the input, with the slack the loads need
    let groups: usize = b.runs[..last].iter().map(|r| r.1 as usize).sum();
    if !all || groups * 125 + 1024 > b.data.len() || b.r0.live != 0 {
        return run_a(b, chunk, patches, syms);
    }
    let d = b.data.as_ptr();
    let out = syms.bytes.as_mut_ptr();
    let j = &mut *st.j;
    let mut p = 0usize;
    let mut k = 0usize;
    for &(g, m) in &b.runs[..last] {
        let t = &b.tables[g as usize];
        let s = &steps[g as usize];
        let n = m as usize * GROUP;
        let stop = k + n;
        let mut fours = n / 4;
        let mut base = p & !7;
        let mut q = p - base;
        let mut fill = Fill { f: 0 };
        macro_rules! ready {
            () => {
                while q >= fill.ready() {
                    if fill.f >= CAP {
                        base += q & !7;
                        q &= 7;
                        fill.f = 0;
                    }
                    extend::<4>(s, d.add(base / 8), j, &mut fill);
                }
            };
        }
        macro_rules! spell {
            ($q:expr, $i:expr) => {{
                let e = *t.lut.get_unchecked((window(d, base + $q) >> 54) as usize);
                *out.add(k + $i) = (e >> SYM1) as u8;
                if e >> CNT_SH == 0 {
                    // at most 10 bits: the symbol 256, or a premature end
                    a::huff::cold();
                    if e & SYM256 != 0 {
                        syms.pos256.push((k + $i) as u32);
                        *out.add(k + $i) = 255;
                    } else if e & EOB_FAST != 0 {
                        syms.bytes.set_len(k + $i);
                        let end = base + $q + (e & 63) as usize;
                        return (Ok(()), Bits::at(&b.data, end as u64).parts().1);
                    }
                }
            }};
        }
        macro_rules! scalar {
            ($c:expr) => {{
                a::huff::cold();
                let mut at = base + q;
                for i in 0..$c {
                    let (v, next) = slow(t, &b.data, at);
                    at = next;
                    match v {
                        Err(e) => return (Err(e), b.r0),
                        Ok(v) if v == t.eob => {
                            syms.bytes.set_len(k + i);
                            return (Ok(()), Bits::at(&b.data, at as u64).parts().1);
                        }
                        Ok(v) => {
                            *out.add(k + i) = v.min(255) as u8;
                            if v == 256 {
                                syms.pos256.push((k + i) as u32);
                            }
                        }
                    }
                }
                q = at - base;
                // a restart if the slow codes ran past what is held
                if q > fill.f {
                    base += q & !7;
                    q &= 7;
                    fill.f = 0;
                }
            }};
        }
        while fours > 0 {
            ready!();
            let d4 = *j.j4.get_unchecked(q);
            if d4 >= POISON {
                scalar!(4);
            } else {
                if SPELL {
                    let q1 = q + *j.j1.get_unchecked(q) as usize;
                    let q2 = q + *j.j2.get_unchecked(q) as usize;
                    let q3 = q2 + *j.j1.get_unchecked(q2) as usize;
                    spell!(q, 0);
                    spell!(q1, 1);
                    spell!(q2, 2);
                    spell!(q3, 3);
                }
                q += d4 as usize;
            }
            k += 4;
            fours -= 1;
        }
        if n & 2 != 0 {
            ready!();
            let d2 = *j.j2.get_unchecked(q);
            if d2 >= POISON {
                scalar!(2);
            } else {
                if SPELL {
                    let q1 = q + *j.j1.get_unchecked(q) as usize;
                    spell!(q, 0);
                    spell!(q1, 1);
                }
                q += d2 as usize;
            }
        }
        k = stop;
        p = base + q;
    }
    syms.bytes.set_len(k);
    let r = Bits::at(&b.data, p as u64).parts().1;
    runs_from(&b.tables, &b.runs[last..], r, &b.data, chunk, patches, syms)
}

/// D1, D2, D4: the dense work alone, over each run's true extent (free), nothing consumed
#[target_feature(enable = "avx2,bmi2")]
#[inline(never)]
unsafe fn run_d<const D: usize>(b: &Block, st: &mut State) {
    let mut steps = [Steps::default(); MAX_GROUPS];
    for g in 0..MAX_GROUPS {
        if b.used >> g & 1 != 0 {
            steps[g] = Steps::new(&b.tables[g]);
        }
    }
    for (&(g, _), w) in b.runs.iter().zip(b.starts.windows(2)) {
        let (mut at, end) = (w[0] as usize & !7, w[1] as usize);
        while at < end {
            let mut fill = Fill { f: 0 };
            while fill.f < CAP && at + fill.f < end {
                extend::<D>(&steps[g as usize], b.data.as_ptr().add(at / 8), &mut st.j, &mut fill);
            }
            at += fill.f;
        }
        std::hint::black_box(&mut st.j);
    }
}

/// The capture's reader may hold live bits: move them into the data so bit 0 is the start.
fn normalise(b: &mut Block) {
    let live = b.r0.live as usize;
    let mut bits = b.r0.buf;
    let bytes = live.div_ceil(8);
    // the first `8 * bytes - live` bits of the new data are padding; shift everything instead
    let mut out = Vec::with_capacity(b.data.len() + 8);
    let odd = live % 8;
    for _ in 0..live / 8 {
        out.push((bits >> 56) as u8);
        bits <<= 8;
    }
    if odd == 0 {
        out.extend_from_slice(&b.data);
    } else {
        let mut acc = (bits >> 56) as u32 >> (8 - odd);
        for &x in &b.data {
            acc = (acc << 8) | x as u32;
            out.push((acc >> odd) as u8);
        }
        out.push((acc << (8 - odd)) as u8);
    }
    let _ = bytes;
    b.data = out;
    let end = b.end.bit_pos() + live as u64;
    b.r0 = Reg { pos: 0, buf: 0, live: 0 };
    b.end = Bits::at(&b.data, end).parts().1;
}

fn run_arm(arm: &str, b: &Block, st: &mut State, chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut SymBuf) -> (Result<(), ErrorKind>, Reg) {
    syms.bytes.clear();
    syms.pos256.clear();
    unsafe {
        match arm {
            "A" => run_a(b, chunk, patches, syms),
            "O1" => { run_o1(b, syms); (Ok(()), b.end) }
            "O2" => { run_o2(b, syms); (Ok(()), b.end) }
            "D1" => { run_d::<1>(b, st); (Ok(()), b.end) }
            "D2" => { run_d::<2>(b, st); (Ok(()), b.end) }
            "D4" => { run_d::<4>(b, st); (Ok(()), b.end) }
            "P0" => run_p::<false>(b, st, chunk, patches, syms),
            "P" => run_p::<true>(b, st, chunk, patches, syms),
            _ => panic!("unknown arm {arm}"),
        }
    }
}

fn census(name: &str, blocks: &[Block]) {
    let (mut n, mut bits, mut over8, mut over10, mut runs, mut bad) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for b in blocks {
        n += b.lens.len() as u64;
        bits += b.lens.iter().map(|&l| l as u64).sum::<u64>();
        over8 += b.lens.iter().filter(|&&l| l > 8).count() as u64;
        over10 += b.lens.iter().filter(|&&l| l > 10).count() as u64;
        runs += b.runs.len() as u64;
        bad += (0..MAX_GROUPS).any(|g| b.used >> g & 1 != 0 && !Steps::new(&b.tables[g]).ok) as u64;
    }
    println!(
        "{name}: blocks {} (outside the representation {bad}), symbols {n}, runs {runs}, bits/symbol {:.3}, >8 bits {:.4}, >10 bits {:.4}, symbols/lookup {:.3}",
        blocks.len(), bits as f64 / n as f64, over8 as f64 / n as f64, over10 as f64 / n as f64,
        n as f64 / blocks.iter().map(|b| b.looks.len()).sum::<usize>() as f64
    );
}

fn main() {
    assert!(std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("avx2"));
    let args: Vec<String> = std::env::args().collect();
    let rounds: usize = args[1].parse().unwrap();
    let arms: Vec<&str> = args[2].split(',').collect();
    assert_eq!(arms[0], "A");
    let mut chunk = Box::new([0u8; CHUNK_LEN]);
    let mut patches = Box::<Patches>::default();
    let mut st = State { j: Box::new(unsafe { std::mem::zeroed() }) };
    let mut syms = SymBuf::default();
    syms.bytes.reserve(1 << 20);
    for path in &args[3..] {
        let mut blocks = Vec::new();
        load(path, &mut blocks);
        for b in &mut blocks {
            normalise(b);
            receipts(b);
        }
        census(path, &blocks);
        for (bi, b) in blocks.iter().enumerate() {
            let (res, r) = run_arm("A", b, &mut st, &mut chunk, &mut patches, &mut syms);
            assert!(r.bit_pos() == b.end.bit_pos() && res.is_ok() == b.ok, "A differs from the capture");
            let want = syms.clone();
            for arm in &arms[1..] {
                let (res2, r2) = run_arm(arm, b, &mut st, &mut chunk, &mut patches, &mut syms);
                assert!(res2 == res && r2.bit_pos() == r.bit_pos(), "{path} block {bi}: {arm} ends elsewhere");
                assert!(*arm == "P0" || arm.starts_with('D') || syms == want, "{path} block {bi}: {arm} symbols differ");
            }
        }
        println!("exact: {}", arms.join(","));
        let mut t = vec![Vec::new(); arms.len()];
        for round in 0..rounds + 1 {
            for k in 0..arms.len() {
                let ai = (k + round) % arms.len();
                let t0 = Instant::now();
                for b in &blocks {
                    std::hint::black_box(run_arm(arms[ai], b, &mut st, &mut chunk, &mut patches, &mut syms));
                }
                if round > 0 {
                    t[ai].push(t0.elapsed().as_secs_f64() * 1e3);
                }
            }
        }
        if rounds == 0 {
            continue;
        }
        let med = |v: &[f64]| {
            let mut v = v.to_vec();
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        println!("arm\tmedian_ms\tpaired_vs_A\tmin\tmax");
        for i in 0..arms.len() {
            let q: Vec<f64> = t[i].iter().zip(&t[0]).map(|(x, y)| x / y).collect();
            println!("{}\t{:.3}\t{:.4}\t{:.3}\t{:.3}", arms[i], med(&t[i]), med(&q),
                q.iter().cloned().fold(f64::INFINITY, f64::min), q.iter().cloned().fold(0.0, f64::max));
        }
    }
}
