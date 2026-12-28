//! usage: answers SEED FROM TO [sound|wrong|damaged|any] [levels, as 1129]     cases of the generator, the two trees compared
//!        answers file FILE..                                                 the same for files
mod cases;
mod gen;
use cases::*;
use gen::*;

#[derive(PartialEq, Clone)]
enum Got {
    Out(Vec<u8>, bool),
    No(String),
}
impl std::fmt::Debug for Got {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Got::Out(o, by) => write!(f, "{} bytes {:08x}{}", o.len(), crc(o), if *by { " by the fallback" } else { "" }),
            Got::No(e) => write!(f, "{e}"),
        }
    }
}

macro_rules! tree {
    ($name:ident) => {
        mod $name {
            use super::Got;
            use $name::placed::contiguous as c;
            fn got(r: Result<(Vec<u8>, bool), $name::Error>) -> Got {
                match r {
                    Ok((o, by)) => Got::Out(o, by),
                    Err(e) => Got::No(format!("{e:?} | {e}")),
                }
            }
            pub fn direct(d: &[u8], w: usize, reserve: usize, limit: usize) -> Got {
                got(c::decode_direct_within(d, w, reserve, limit))
            }
            pub fn whole(d: &[u8], w: usize) -> Got {
                got(c::decode_whole(d, w, w))
            }
            pub fn limited(d: &[u8], w: usize, limit: usize) -> Got {
                got(c::decode_limited(d, w, w, limit))
            }
            pub fn into(d: &[u8], to: &mut [u8], w: usize) -> Option<usize> {
                c::try_decode_into(d, to, w)
            }
            pub fn public(d: &[u8], w: usize) -> Got {
                let m = $name::parallel::Machine::of(10, 2, 20 << 20);
                got($name::parallel::with_machine(m, || $name::decode_parallel(d, w)).map(|o| (o, false)))
            }
            pub fn plain(d: &[u8]) -> Got {
                got($name::decode(d).map(|o| (o, false)))
            }
        }
    };
}
tree!(stock);
tree!(cand);

struct Sums {
    cases: u64,
    runs: u64,
    taken: u64,
    refused: u64,
    errors: u64,
    bad: u64,
    slow: u64,
    stock_slow: u64,
}

fn hush<T>(f: impl FnOnce() -> T) -> T {
    f()
}

fn compare(c: &Case, i: u64, sums: &mut Sums, all: bool) {
    let say = |what: String, sums: &mut Sums| {
        sums.bad += 1;
        println!("CASE {i}: {what}\n  {}", c.what);
    };
    sums.cases += 1;
    let n = c.raw.as_ref().map_or(4 << 20, Vec::len);
    let (mut a, mut b) = (vec![0u8; n], vec![0u8; n]);
    for w in [1, 2, 4, 10] {
        sums.runs += 1;
        let x = hush(|| stock::into(&c.d, &mut a, w));
        let y = hush(|| cand::into(&c.d, &mut b, w));
        match (x, y) {
            (Some(p), Some(q)) => {
                sums.taken += 1;
                if p != q || a[..p] != b[..q] {
                    say(format!("into, {w} workers: {p} and {q} bytes, not alike"), sums);
                }
                if let Some(raw) = &c.raw {
                    if raw[..] != b[..q] {
                        say(format!("into, {w} workers: not what was put in"), sums);
                    }
                }
            }
            (None, None) => {
                sums.refused += 1;
                if c.raw.is_some() && c.direct {
                    sums.stock_slow += 1;
                    println!("(case {i}, {w} workers: sound, and neither takes it)\n  {}", c.what);
                }
            }
            (Some(_), None) => {
                sums.slow += 1;
                say(format!("into, {w} workers: only the shipped one takes it"), sums);
            }
            (None, Some(_)) => say(format!("into, {w} workers: only the patched one takes it"), sums),
        }
    }
    let w = [1, 2, 4, 10][(i % 4) as usize];
    let both = |name: &str, x: Got, y: Got, sums: &mut Sums| {
        sums.runs += 1;
        if x != y {
            say(format!("{name}, {w} workers: shipped {x:?}; patched {y:?}"), sums);
        }
        if let Got::No(_) = x {
            sums.errors += 1;
        }
        match (&c.raw, &y) {
            (Some(raw), Got::Out(o, _)) if o == raw => {}
            (None, _) => {}
            _ => say(format!("{name}, {w} workers: sound, but {y:?} (shipped {x:?})"), sums),
        }
    };
    let m = usize::MAX;
    both("direct", stock::direct(&c.d, w, m, m), cand::direct(&c.d, w, m, m), sums);
    let k = i / 4 % 5;
    if k == 0 || all {
        // epochs that end for want of room
        let r = [0, 1, 4096, 100_000, 300_000][(i / 20 % 5) as usize];
        both("grown", stock::direct(&c.d, w, r, m), cand::direct(&c.d, w, r, m), sums);
    }
    if k == 1 || all {
        let l = n.saturating_sub((i / 20 % 3) as usize);
        both("within", stock::direct(&c.d, w, m, l), cand::direct(&c.d, w, m, l), sums);
    }
    if k == 2 || all {
        both("whole", stock::whole(&c.d, w), cand::whole(&c.d, w), sums);
    }
    if k == 3 || all {
        let l = [0, 1 << 20, n][(i / 20 % 3) as usize];
        both("limited", stock::limited(&c.d, w, l), cand::limited(&c.d, w, l), sums);
    }
    if k == 4 || all {
        both("public", stock::public(&c.d, 10), cand::public(&c.d, 10), sums);
        both("plain", stock::plain(&c.d), cand::plain(&c.d), sums);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if std::env::var_os("LOUD").is_none() {
        std::panic::set_hook(Box::new(|p| {
            // (the pool takes a panic for a refusal; here it is to be seen)
            println!("PANIC {p}");
        }));
    }
    let mut s = Sums { cases: 0, runs: 0, taken: 0, refused: 0, errors: 0, bad: 0, slow: 0, stock_slow: 0 };
    if a[0] == "file" {
        for f in &a[1..] {
            let d = std::fs::read(f).unwrap();
            // (the output is as long as the shipped decoder says, so that nothing is refused for want of room)
            let raw = ::stock::decode(&d).ok();
            let small = raw.as_ref().map_or(0, Vec::len) < 200 << 20;
            let (t, r) = (s.taken, s.refused);
            let c = Case { d, raw, direct: false, what: f.clone() };
            for i in 0..if small { 4 } else { 1 } {
                compare(&c, i * 21 + 2, &mut s, small);
            }
            println!("{}: sound {}, taken by both {}, by neither {}", f.rsplit('/').next().unwrap(), c.raw.is_some(), s.taken - t, s.refused - r);
        }
    } else if a[0] == "long" {
        // a block about as long as the window that it is read in
        let window = (64usize << 20) * 8;
        for (i, by) in [-4000i64, -80, -16, -12, -8, -4, 0, 4, 8, 12, 80, 4000].into_iter().enumerate() {
            let make = |pairs: usize| {
                let mut rng = Rng::new(77 + i as u64 / 3);
                let mut o = Bits::default();
                let (mut all, mut raw, mut first, mut what) = (0u32, Vec::new(), 0, String::new());
                o.put(0x425a_6831, 32);
                for j in 0..3u64 {
                    if j == 1 {
                        PAIRS.store(pairs, std::sync::atomic::Ordering::Relaxed);
                    }
                    let b = block(&mut rng, &mut o, 1, Wrong::Nothing, Some(Shape { values: 60, rows: 90_000, width: 1, mean: 6.0, deep: 2, strips: 50 }), &[]);
                    if j == 1 {
                        first = (b.to - b.from / 8 * 8) as usize;
                        what = format!("from {} to {}", b.from, b.to);
                    }
                    all = all.rotate_left(1) ^ b.crc;
                    raw.extend(b.raw);
                }
                o.put48(END);
                o.put(all.into(), 32);
                o.close(0);
                (o.d, raw, first, what)
            };
            let bits = make(0).2;
            let (d, raw, now, what) = make((window as i64 + by - bits as i64) as usize / 4);
            let what = format!("{what}: {now} bits, {} more than the window", now as i64 - window as i64);
            println!("{what}");
            compare(&Case { d, raw: Some(raw), direct: false, what }, i as u64, &mut s, false);
            println!("  taken by both {} by neither {}", s.taken, s.refused);
        }
    } else {
        let n = |i: usize| a[i].parse::<u64>().unwrap();
        let kind = a.get(3).map_or("any", |x| x);
        let levels = a.get(4).map_or("1", |x| x).as_bytes();
        let real: Vec<Vec<u8>> = std::env::var("REAL")
            .map(|x| x.split(':').map(|f| std::fs::read(f).unwrap()).collect())
            .unwrap_or_default();
        SMALL.store(std::env::var_os("SMALL").is_some(), std::sync::atomic::Ordering::Relaxed);
        for i in n(1)..n(2) {
            let c = case(n(0), i, kind, levels, &real);
            if std::env::var_os("SHOW").is_some() {
                println!("{i}: {} bytes; {}", c.d.len(), c.what);
            }
            if let Some(to) = std::env::var_os("SAVE") {
                std::fs::write(to, &c.d).unwrap();
            }
            compare(&c, i, &mut s, false);
        }
    }
    println!(
        "{} cases, {} runs of each: into: {} taken by both, {} by neither ({} of sound ones), only shipped {}; {} errors alike; {} not alike",
        s.cases, s.runs, s.taken, s.refused, s.stock_slow, s.slow, s.errors, s.bad
    );
    #[cfg(join_census)]
    for (what, n) in ::cand::join_census::take() {
        println!("census {n:>8} {what}");
    }
}
