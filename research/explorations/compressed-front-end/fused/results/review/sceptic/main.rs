//! What a decoder tree makes of files and of damaged files, a line a case. `../run.py` builds this with the joined tree and with the
//! stock one and compares the lines.
//!
//! usage: compare whole THREADS,.. FILE..        every file at every thread count, by both routes
//!        compare once THREADS FILE              one file, once, by the direct route
//!        compare compose OUT FILE..             files put together from blocks of FILE.., with levels mixed; prints their names
//!        compare damage SEED FROM TO FILE..     cases FROM..TO of the damage that SEED gives, on FILE..
use mibz2::placed::contiguous::decode_direct_within;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const BLOCK: u64 = 0x3141_5926_5359;
const END: u64 = 0x1772_4538_5090;

/// The system's allocator with the bytes that are allocated counted, for `once`
struct Counted;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
static ALL: AtomicUsize = AtomicUsize::new(0);
fn more(n: usize) {
    ALL.fetch_add(n, Relaxed);
    MOST.fetch_max(NOW.fetch_add(n, Relaxed) + n, Relaxed);
}
// SAFETY: the system's allocator, and counters
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        more(l.size());
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        more(l.size());
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if n > l.size() {
            more(n - l.size());
        } else {
            NOW.fetch_sub(l.size() - n, Relaxed);
        }
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static COUNTED: Counted = Counted;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        for _ in 0..8 {
            r.next();
        }
        r
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn hash(d: &[u8]) -> u64 {
    let mut h = d.len() as u64 ^ 0xcbf2_9ce4_8422_2325;
    for c in d.chunks(8) {
        let mut x = [0; 8];
        x[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(x)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 29;
    }
    h
}

fn bits(d: &[u8], at: u64, n: u32) -> u64 {
    (0..u64::from(n)).fold(0, |v, i| {
        let b = at + i;
        v << 1 | u64::from(d.get((b / 8) as usize).map_or(0, |x| x >> (7 - b % 8) & 1))
    })
}

/// Every place of the block magic and of the end magic
fn marks(d: &[u8]) -> Vec<(u64, bool)> {
    let (mut v, mut out) = (0u64, Vec::new());
    for (i, &x) in d.iter().enumerate() {
        v = v << 8 | u64::from(x);
        for s in 0..8 {
            let m = v >> s & 0xffff_ffff_ffff;
            if m == BLOCK || m == END {
                let end = i as u64 * 8 + 8 - s;
                if end >= 48 {
                    out.push((end - 48, m == BLOCK));
                }
            }
        }
    }
    out.sort_unstable();
    out
}

struct Out(Vec<u8>, u32);
impl Out {
    fn put(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            if self.1 == 0 {
                self.0.push(0);
                self.1 = 8;
            }
            self.1 -= 1;
            *self.0.last_mut().unwrap() |= ((v >> i & 1) as u8) << self.1;
        }
    }
    fn copy(&mut self, d: &[u8], from: u64, to: u64) {
        let mut at = from;
        while at < to {
            let n = (to - at).min(32) as u32;
            self.put(bits(d, at, n), n);
            at += u64::from(n);
        }
    }
}

/// A block of a file: its bits, and its CRC
#[derive(Clone, Copy)]
struct Piece {
    file: usize,
    from: u64,
    to: u64,
    level: u8,
}

fn pieces(files: &[Vec<u8>]) -> Vec<Piece> {
    let mut all = Vec::new();
    for (file, d) in files.iter().enumerate() {
        let m = marks(d);
        let mut level = d[3];
        for w in m.windows(2) {
            if w[0].1 {
                all.push(Piece { file, from: w[0].0, to: w[1].0, level });
            } else {
                // the next stream's header stands before its first block
                level = d[(w[1].0 / 8) as usize - 1];
            }
        }
    }
    all
}

/// Streams of the pieces given; the level as given for each stream, its CRC right if `sound`
fn compose(files: &[Vec<u8>], streams: &[(u8, Vec<Piece>)], sound: bool) -> Vec<u8> {
    let mut o = Out(Vec::new(), 0);
    for (level, blocks) in streams {
        o.1 = 0;
        o.0.extend(b"BZh");
        o.0.push(*level);
        let mut crc = 0u32;
        for b in blocks {
            o.copy(&files[b.file], b.from, b.to);
            crc = crc.rotate_left(1) ^ bits(&files[b.file], b.from + 48, 32) as u32;
        }
        o.put(END, 48);
        o.put(u64::from(crc) ^ u64::from(!sound), 32);
    }
    o.0
}

fn say(name: &str, d: &[u8], threads: usize, public: bool) {
    let route = if public { "public" } else { "direct" };
    let got = if public {
        mibz2::parallel::with_general_from(1, || mibz2::decode_parallel(d, threads)).map(|o| (o, false))
    } else {
        decode_direct_within(d, threads, usize::MAX, usize::MAX)
    };
    match got {
        Ok((o, fallback)) => println!("{name} {threads} {route}: {} bytes {:016x}{}", o.len(), hash(&o), if fallback { " fallback" } else { "" }),
        Err(e) => println!("{name} {threads} {route}: {e:?} | {e}"),
    }
}

fn read(names: &[String]) -> Vec<Vec<u8>> {
    names.iter().map(|n| std::fs::read(n).expect(n)).collect()
}

/// Places of a block from its header on where every rule can be broken
fn place(d: &[u8], b: u64, len: u64, rng: &mut Rng, part: u64) -> u64 {
    let used = bits(d, b + 105, 16);
    let mut at = b + 105 + 16;
    for i in 0..16 {
        if used >> (15 - i) & 1 == 1 {
            at += 16;
        }
    }
    let sels = bits(d, at + 3, 15);
    let lists = at + 18;
    // (a selector has two bits, about; the tables follow)
    let (from, n) = match part {
        0 => (b, 48),
        1 => (b + 48, 32),
        2 => (b + 80, 25),
        3 => (b + 105, at - b - 105),
        4 => (at, 18),
        5 => (lists, sels + sels / 2),
        6 => (lists + sels + sels / 2, 3_000 + sels),
        7 => (b, len),
        _ => (b + len - len.min(400), len.min(400)),
    };
    from + rng.below(n.max(1))
}

fn damaged(rng: &mut Rng, files: &[Vec<u8>], pieces: &[Piece]) -> (String, Vec<u8>) {
    let kind = rng.below(20);
    if kind < 4 {
        // blocks joined, swapped, given twice or left out, under levels and CRCs that are right or not
        let mut streams = Vec::new();
        for _ in 0..1 + rng.below(3) {
            let blocks: Vec<Piece> = (0..1 + rng.below(4)).map(|_| pieces[rng.below(pieces.len() as u64) as usize]).collect();
            let top = blocks.iter().map(|b| b.level).max().unwrap();
            let level = if rng.below(5) == 0 { b'1' + rng.below(9) as u8 } else { top };
            streams.push((level, blocks));
        }
        let sound = rng.below(4) != 0;
        let mut d = compose(files, &streams, sound);
        let mut what = format!("compose({},{sound})", streams.len());
        if rng.below(3) == 0 {
            let at = rng.below(d.len() as u64 * 8);
            d[(at / 8) as usize] ^= 128 >> (at % 8);
            what += &format!("+flip({at})");
        }
        return (what, d);
    }
    let file = rng.below(files.len() as u64) as usize;
    let mut d = files[file].clone();
    let own: Vec<Piece> = pieces.iter().filter(|p| p.file == file).copied().collect();
    let first = rng.below(own.len() as u64) as usize;
    let mut what = format!("file{file}");
    if kind == 4 {
        let at = rng.below(d.len() as u64);
        d.truncate(at as usize);
        return (format!("{what} cut({at})"), d);
    }
    if kind == 5 {
        // cut inside a block's header or just before its end
        let p = own[first];
        let at = if rng.below(2) == 0 { p.from + rng.below(4_000) } else { p.to - rng.below(400) } / 8;
        d.truncate(at as usize);
        return (format!("{what} cut({at})"), d);
    }
    if kind == 6 {
        // a stretch written over
        let p = own[first];
        let at = place(&d, p.from, p.to - p.from, rng, 7) / 8;
        let (n, x) = (1 + rng.below(3_000), [0, 255, 0x55, 0x31][rng.below(4) as usize]);
        let to = (at + n).min(d.len() as u64);
        d[at as usize..to as usize].fill(x);
        return (format!("{what} fill({at},{n},{x})"), d);
    }
    if kind == 7 {
        // a false magic in a block, or bytes put in or taken out
        let at = rng.below(d.len() as u64 - 8) as usize;
        match rng.below(3) {
            0 => d[at..at + 6].copy_from_slice(&BLOCK.to_be_bytes()[2..]),
            1 => _ = d.remove(at),
            _ => d.insert(at, rng.below(256) as u8),
        }
        return (format!("{what} splice({at})"), d);
    }
    // one block, or it and the next: so the first, the second or both of a pair
    let both = rng.below(3) == 0 && first + 1 < own.len();
    for p in &own[first..=first + usize::from(both)] {
        let part = rng.below(9);
        for _ in 0..1 + rng.below(3) / 2 {
            let at = place(&files[file], p.from, p.to - p.from, rng, part).min(d.len() as u64 * 8 - 1);
            d[(at / 8) as usize] ^= 128 >> (at % 8);
            what += &format!(" part{part}({at})");
        }
    }
    (what, d)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<u64>().expect("a number");
    match a[0].as_str() {
        "whole" => {
            for (name, d) in a[2..].iter().zip(read(&a[2..])) {
                let name = name.rsplit('/').next().unwrap();
                for t in a[1].split(',').map(|t| t.parse().unwrap()) {
                    say(name, &d, t, false);
                    say(name, &d, t, true);
                }
            }
        }
        // (nothing else in the process: for its memory)
        "once" => {
            let d = std::fs::read(&a[2]).unwrap();
            let before = NOW.load(Relaxed);
            MOST.store(before, Relaxed);
            ALL.store(0, Relaxed);
            let got = decode_direct_within(&d, n(1) as usize, usize::MAX, usize::MAX).unwrap();
            let k = |n: usize| n / 1000;
            println!(
                "{} bytes{}; {} kB at most beside the input, {} beside the output too; {} allocated in all",
                got.0.len(),
                if got.1 { " by the fallback" } else { "" },
                k(MOST.load(Relaxed) - before),
                k(MOST.load(Relaxed) - before - got.0.len()),
                k(ALL.load(Relaxed)),
            );
        }
        "compose" => {
            let files = read(&a[2..]);
            let all = pieces(&files);
            let mut rng = Rng::new(12);
            for f in 0..12 {
                let mut streams = Vec::new();
                for _ in 0..6 + rng.below(8) {
                    let level = b'1' + rng.below(9) as u8;
                    let of: Vec<_> = all.iter().filter(|p| p.level <= level).collect();
                    if !of.is_empty() {
                        streams.push((level, (0..rng.below(6)).map(|_| *of[rng.below(of.len() as u64) as usize]).collect()));
                    }
                }
                let name = format!("{}/mixed-{f}.bz2", a[1]);
                std::fs::write(&name, compose(&files, &streams, true)).unwrap();
                println!("{name}");
            }
        }
        "damage" => {
            let files = read(&a[4..]);
            let all = pieces(&files);
            for case in n(2)..n(3) {
                let mut rng = Rng::new(n(1) << 32 | case);
                let (what, d) = damaged(&mut rng, &files, &all);
                let threads = [1, 2, 3, 4, 10][(case % 5) as usize];
                say(&format!("{case} {what}"), &d, threads, case % 7 == 0);
            }
        }
        x => panic!("{x}?"),
    }
    #[cfg(join_census)]
    for (what, n) in mibz2::join_census::take() {
        eprintln!("census {n:>8} {what}");
    }
}
