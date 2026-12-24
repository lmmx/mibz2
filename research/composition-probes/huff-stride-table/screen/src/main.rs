//! Paid screen of the stride table (../CONTRACT.md). Every arm starts from a block's code lengths:
//! arm A is production's `Huff::build_into` and `decode_runs`, verbatim (src/a, a3dff72abe, whose
//! huff.rs, bits.rs and block.rs equal master's at 8cc3954e apart from visibility); the others
//! build stride tables too. `*b` arms time construction alone.
//!
//!   huff-stride-screen ROUNDS ARMS DUMP...
//!   HST_PARITY=0|1  even or odd blocks only      HST_FUZZ=N  N malformed cases a corpus
#![allow(clippy::too_many_arguments)]
mod a;
mod dump;
mod sink;
mod stride;
mod variants;

use a::bits::Reg;
use a::huff::{Huff, Patches, SymSink, CHUNK_LEN, GROUP};
use a::ErrorKind;
use dump::{Block, MAX_GROUPS};
use sink::SymBuf;
use std::time::Instant;
use stride::Book;

type Out = (Result<(), ErrorKind>, Reg);

struct Scratch {
    tables: Box<[Huff; MAX_GROUPS]>,
    books: Box<[Book; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
    syms: SymBuf,
}

/// production's gates (src/block.rs: PAIR_GATE_SEL, TRIPLE_GATE_SEL)
fn gates(b: &Block) -> (bool, bool) {
    (b.n_sel >= 64, b.n_sel >= 1024)
}

fn build_a(b: &Block, tables: &mut [Huff; MAX_GROUPS]) {
    let (pairs, triples) = gates(b);
    for (t, lens) in tables.iter_mut().zip(&b.lens) {
        if !lens.is_empty() {
            t.build_into(lens, pairs, triples);
        }
    }
}

fn build_s(b: &Block, books: &mut [Book; MAX_GROUPS]) {
    let (pairs, triples) = gates(b);
    let mut groups = [0usize; MAX_GROUPS];
    for &(g, n) in &b.runs {
        groups[g as usize] += n as usize;
    }
    for ((t, lens), &n) in books.iter_mut().zip(&b.lens).zip(&groups) {
        if !lens.is_empty() {
            t.h.build_into(lens, pairs, triples);
            t.on = false;
            if triples {
                t.build_stride(lens, n);
            }
        }
    }
}

/// `decode_runs_inner` under the BMI2 wrapper, verbatim from src/block.rs at a3dff72abe, over an
/// arm's table type and kernel
macro_rules! driver {
    ($name:ident, $table:ty, |$t:ident, $r:ident, $d:ident, $c:ident, $p:ident, $ck:ident, $s:ident, $n:ident| $kernel:expr) => {
        #[target_feature(enable = "bmi2")]
        #[inline(never)]
        unsafe fn $name(
            tables: &[$table; MAX_GROUPS],
            runs: &[(u8, u16)],
            mut r: Reg,
            data: &[u8],
            chunk: &mut [u8; CHUNK_LEN],
            patches: &mut Patches,
            syms: &mut SymBuf,
        ) -> Out {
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
                    let ($t, $r, $d, $c, $p, $ck, $s, $n) =
                        (t, &mut r, data, &mut *chunk, &mut *patches, &mut ck, &mut *syms, take * GROUP);
                    match $kernel {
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
driver!(run_a, Huff, |t, r, d, c, p, ck, s, n| t.decode_run(r, d, c, p, ck, s, n));
driver!(run_s1, Book, |t, r, d, c, p, ck, s, n| variants::s1::kernel(t, r, d, c, p, ck, s, n));
driver!(run_s2, Book, |t, r, d, c, p, ck, s, n| variants::s2::kernel(t, r, d, c, p, ck, s, n));
driver!(run_d1, Book, |t, r, d, c, p, ck, s, n| variants::d1::kernel(t, r, d, c, p, ck, s, n));
driver!(run_d2, Book, |t, r, d, c, p, ck, s, n| variants::d2::kernel(t, r, d, c, p, ck, s, n));

const ARMS: &[&str] = &["A", "S1", "S2", "Ab", "Sb", "D1", "D2"];

fn run(arm: &str, b: &Block, x: &mut Scratch) -> Out {
    x.syms.bytes.clear();
    x.syms.pos256.clear();
    let (c, p, s) = (&mut *x.chunk, &mut *x.patches, &mut x.syms);
    // SAFETY (the `run_*` calls): `main` checked BMI2; the bodies are safe Rust
    match arm {
        "A" => {
            build_a(b, &mut x.tables);
            unsafe { run_a(&x.tables, &b.runs, b.r0, &b.data, c, p, s) }
        }
        "S1" => {
            build_s(b, &mut x.books);
            unsafe { run_s1(&x.books, &b.runs, b.r0, &b.data, c, p, s) }
        }
        "S2" => {
            build_s(b, &mut x.books);
            unsafe { run_s2(&x.books, &b.runs, b.r0, &b.data, c, p, s) }
        }
        "D1" => {
            build_s(b, &mut x.books);
            unsafe { run_d1(&x.books, &b.runs, b.r0, &b.data, c, p, s) }
        }
        "D2" => {
            build_s(b, &mut x.books);
            unsafe { run_d2(&x.books, &b.runs, b.r0, &b.data, c, p, s) }
        }
        "Ab" => {
            build_a(b, &mut x.tables);
            std::hint::black_box(&x.tables);
            (Ok(()), b.r0)
        }
        "Sb" => {
            build_s(b, &mut x.books);
            std::hint::black_box(&x.books);
            (Ok(()), b.r0)
        }
        _ => panic!("unknown arm {arm}"),
    }
}

fn is_decode(arm: &str) -> bool {
    !arm.ends_with('b') && !arm.starts_with('D')
}

/// Same bit position and the same next bits, whatever the refill schedule
fn same_bits(x: &Reg, y: &Reg) -> bool {
    let n = x.live.min(y.live);
    x.bit_pos() == y.bit_pos() && (n == 0 || (x.buf >> (64 - n)) == (y.buf >> (64 - n)))
}

fn exact(name: &str, blocks: &[Block], arms: &[&str], x: &mut Scratch) {
    let (mut n_syms, mut on, mut used) = (0usize, 0usize, 0usize);
    for (bi, b) in blocks.iter().enumerate() {
        let reference = dump::reference(b);
        let (res, r) = run("A", b, x);
        assert!(same_bits(&r, &b.end) && res.is_ok() == b.ok, "{name}: A differs from the capture");
        for (g, t) in x.tables.iter().enumerate().filter(|(g, _)| !b.lens[*g].is_empty()) {
            let c = &b.tables[g];
            assert!(t.lut == c.lut && t.limit == c.limit && t.base == c.base && t.multi == c.multi, "{name}: A's rebuilt table differs from the capture");
        }
        let want = x.syms.clone();
        assert_eq!(want.bytes.len(), reference.len());
        assert!(want.bytes.iter().zip(&reference).all(|(&w, &s)| w as u16 == s.min(255)));
        n_syms += want.bytes.len();
        build_s(b, &mut x.books);
        for (t, _) in x.books.iter().zip(&b.lens).filter(|(_, l)| !l.is_empty()) {
            used += 1;
            on += t.on as usize;
            if t.on {
                for w in 0..stride::STRIDE_LEN {
                    assert_eq!(t.stride[w], t.stride_by_definition(w), "{name} block {bi} window {w:#x}");
                }
            }
        }
        for arm in arms.iter().filter(|a| is_decode(a)) {
            let (ra, rr) = run(arm, b, x);
            assert!(x.syms == want && ra == res && same_bits(&rr, &r), "{name} block {bi}: {arm} NOT EXACT");
        }
    }
    eprintln!("{name}: {} blocks, {n_syms} symbols exact; stride on {on} of {used} books, each entry checked", blocks.len());
}

fn fuzz(name: &str, blocks: &mut [Block], arms: &[&str], cases: usize, x: &mut Scratch) {
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move |n: usize| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as usize % n.max(1)
    };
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
                b.runs[i].0 = b.runs[j].0;
            }
            _ => {
                let n = 1 + rnd(b.runs.len());
                b.runs.truncate(n);
                b.data.truncate(used.saturating_sub(rnd(64)));
            }
        }
        let (ra, rega) = run("A", b, x);
        let want = x.syms.clone();
        *kinds.entry(format!("{ra:?}")).or_default() += 1;
        for arm in arms.iter().filter(|a| is_decode(a)) {
            let (r, reg) = run(arm, b, x);
            assert!(r == ra && same_bits(&reg, &rega), "{name} case {case}: {arm} {r:?} against {ra:?}");
            assert!(ra.is_err() || x.syms == want, "{name} case {case}: {arm} symbols");
        }
        b.data = data;
        b.runs = runs;
    }
    println!("{name}: {cases} malformed cases agree: {kinds:?}");
}

fn main() {
    assert!(std::is_x86_feature_detected!("bmi2"));
    let args: Vec<String> = std::env::args().collect();
    let rounds: usize = args[1].parse().unwrap();
    let arms: Vec<&str> = args[2].split(',').collect();
    assert!(arms.iter().all(|a| ARMS.contains(a)) && arms[0] == "A");
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
    let mut x = Scratch {
        tables: Box::new(std::array::from_fn(|_| Huff::default())),
        books: Box::new(std::array::from_fn(|_| Book::default())),
        chunk: Box::new([0; CHUNK_LEN]),
        patches: Box::default(),
        syms: SymBuf::default(),
    };
    x.syms.bytes.reserve(1 << 20);
    for path in &args[3..] {
        let name = path.rsplit('/').next().unwrap();
        let mut blocks = Vec::new();
        dump::load(path, &mut blocks);
        if let Some(q) = env("HST_PARITY") {
            let mut i = 0;
            blocks.retain(|_| {
                i += 1;
                (i - 1) % 2 == q
            });
        }
        if let Some(n) = env("HST_FUZZ") {
            fuzz(name, &mut blocks, &arms, n, &mut x);
            continue;
        }
        exact(name, &blocks, &arms, &mut x);
        // each round runs every arm once over every block, in an order rotated by the round
        let mut t: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        for round in 0..rounds + 1 {
            for k in 0..arms.len() {
                let ai = (k + round) % arms.len();
                let t0 = Instant::now();
                for b in &blocks {
                    std::hint::black_box(&run(arms[ai], b, &mut x));
                }
                if round > 0 {
                    t[ai].push(t0.elapsed().as_secs_f64() * 1e3);
                }
            }
        }
        if rounds == 0 {
            continue;
        }
        let med = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        println!("## {name} ({} blocks, {rounds} rounds)\narm\tmedian_ms\tpaired_vs_A\tmin\tmax\twins", blocks.len());
        for i in 0..arms.len() {
            let ratios: Vec<f64> = t[i].iter().zip(&t[0]).map(|(x, y)| x / y).collect();
            let lo = ratios.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = ratios.iter().copied().fold(0.0, f64::max);
            let wins = ratios.iter().filter(|&&q| q < 1.0).count();
            println!("{}\t{:.3}\t{:.4}\t{lo:.3}\t{hi:.3}\t{wins}/{rounds}", arms[i], med(t[i].clone()), med(ratios));
        }
    }
}
