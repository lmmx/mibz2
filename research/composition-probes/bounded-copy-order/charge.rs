//! Stage two. The only inputs in timed work are CJ's compact books.
//! No prebuilt schedules or destination lists.
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::{env, fs, hint::black_box, time::Instant};

mod lengths {
    include!(concat!(env!("CJ"), "/lengths.rs"));
}
use lengths::{Book, Request, Width, GUARD};
include!(concat!(env!("CJ"), "/pieces.rs"));

const W: usize = 256;
struct Pending {
    lanes: [[u64; W]; 7],
    count: [usize; 7],
    used: usize,
}
const _: () = assert!(std::mem::size_of::<Pending>() <= 16 * 1024);

impl Pending {
    fn new() -> Self {
        Self {
            lanes: [[0; W]; 7],
            count: [0; 7],
            used: 0,
        }
    }
    fn flush(&mut self, dst: &mut [u8]) {
        let lane = |k: usize| &self.lanes[k][..self.count[k]];
        fixed::<8, 8>(dst, lane(0));
        fixed::<16, 16>(dst, lane(1));
        fixed::<32, 32>(dst, lane(2));
        fixed::<64, 32>(dst, lane(3));
        fixed::<96, 32>(dst, lane(4));
        fixed::<128, 32>(dst, lane(5));
        for &v in lane(6) {
            let r = Request::unpack(v);
            dst.copy_within(r.src..r.src + r.n, r.dst);
        }
        self.count.fill(0);
        self.used = 0;
    }

    #[inline(always)]
    fn push(&mut self, r: Request, dst: &mut [u8]) {
        let k = Width::Hybrid.bucket(r.n);
        self.lanes[k][self.count[k]] = r.pack();
        self.count[k] += 1;
        self.used += 1;
        if self.used == W {
            self.flush(dst);
        }
    }
}

// The history is in decreasing address order. Unused bytes of a 32-byte
// literal store land to the left of that gap, only on future locations or
// on the guard. A flush only writes the exact pending intervals.
#[inline(always)]
fn deposit(b: &Book, buf: &mut [u8], left: usize, seed: usize, mut gap: usize) {
    let (mut src, mut dst) = (seed, GUARD + left);
    while gap != 0 {
        buf[dst - 32..dst].copy_from_slice(&b.literal[src - 32..src]);
        let n = gap.min(32);
        src -= n;
        dst -= n;
        gap -= n;
    }
}

#[inline(never)]
fn issue(b: &Book, buf: &mut [u8], pending: &mut Pending) {
    let (mut left, mut seed, mut k) = (b.size, b.literal.len(), 0);
    while k < b.code.len() {
        // Same format and extensions as Book::visit.
        let v = b.code[k];
        k += 1;
        let mut n = (v & 63) as usize;
        let mut g = (v >> 6 & 63) as usize;
        if n == 0 {
            if g == 0 {
                let x = b.code[k];
                k += 1;
                n = (x & 65535) as usize;
                g = (x >> 16) as usize;
            } else {
                g = b.code[k] as usize;
                n = b.code[k + 1] as usize;
                k += 2;
            }
        }
        n += 8;
        deposit(b, buf, left, seed, g);
        left -= g + n;
        seed -= g;
        let src = b.size - (v >> 12) as usize - n;
        pending.push(Request { src, dst: left, n }, &mut buf[GUARD..]);
    }
    assert_eq!(seed, left + GUARD);
    deposit(b, buf, left, seed, left);
    if pending.used != 0 {
        pending.flush(&mut buf[GUARD..]);
    }
}

fn run(
    arm: u8,
    books: &[Book],
    buf: &mut [u8],
    pending: &mut Pending,
    truth: Option<&[u8]>,
) -> (usize, u64) {
    let (mut off, mut sum) = (0, 0);
    for b in books {
        let mem = &mut buf[..GUARD + b.size];
        if arm == b'N' {
            chronology(b, &mut mem[GUARD..]);
        } else {
            issue(b, mem, pending);
        }
        let out = &mem[GUARD..];
        if let Some(raw) = truth {
            assert!(out == &raw[off..off + b.size], "mismatch at {off}");
            assert_eq!(pending.used, 0);
            assert_eq!(pending.count, [0; 7]);
        }
        sum = fold(sum, black_box(out));
        off += b.size;
    }
    (off, sum)
}

fn main() {
    let files: Vec<_> = env::args().skip(1).collect();
    let truth = fs::read(&files[1]).unwrap();
    let books = {
        let data = fs::read(&files[0]).unwrap();
        let mut cur = &data[..];
        let v: Vec<_> = (0..431).map(|i| Book::load(&mut cur, i)).collect();
        assert!(cur.is_empty());
        v
    };
    let mut pending = Pending::new();
    let mut buf = vec![0; GUARD + books.iter().map(|i| i.size).max().unwrap()];
    let expected = (209_700_196, 9_775_254_206_421_024_466);
    let mut order = *b"NB";
    for a in order {
        buf.fill(a);
        assert_eq!(
            run(a, &books, &mut buf, &mut pending, Some(&truth)),
            expected
        );
    }
    eprintln!(
        "parity both arms, fold {}, scratch {} B, common loan {} B",
        expected.1,
        std::mem::size_of::<Pending>(),
        buf.len()
    );
    println!("round\tposition\tarm\tns\tbytes\tfold");
    for r in 0..12 {
        for (j, &a) in order.iter().enumerate() {
            let now = Instant::now();
            let out = run(black_box(a), &books, &mut buf, &mut pending, None);
            let ns = now.elapsed().as_nanos();
            assert_eq!(out, expected);
            println!("{r}\t{j}\t{}\t{ns}\t{}\t{}", a as char, out.0, out.1);
        }
        order.reverse();
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn guard_clipping() {
        for gap in [0, 1, 8, 31, 32, 33, 69] {
            let b = Book {
                size: gap,
                raw: gap,
                literal: (0..gap + GUARD).map(|i| i as u8).collect(),
                code: vec![],
            };
            let mut buf = vec![255; gap + GUARD + 1];
            issue(&b, &mut buf, &mut Pending::new());
            assert_eq!(&buf[GUARD..GUARD + gap], &b.literal[GUARD..]);
            assert_eq!(*buf.last().unwrap(), 255);
        }
    }

    #[test]
    fn extensions_and_flush_boundaries() {
        for count in [1, W - 1, W, W + 1, 3 * W] {
            let literal: Vec<_> = (0..GUARD + 173 + 69 + 7)
                .map(|i| ((i * 3) % 251) as u8)
                .collect();
            let mut code = vec![0, (173 << 16) | 165, 1 << 6, 69, 165];
            code.extend(std::iter::repeat_n(1u32, count));
            let size = literal.len() - GUARD + 2 * 173 + 9 * count;
            let b = Book {
                size,
                raw: size,
                literal,
                code,
            };
            let mut expected = vec![0; size];
            chronology(&b, &mut expected);
            let mut buf = vec![91; GUARD + size];
            issue(&b, &mut buf, &mut Pending::new());
            assert_eq!(&buf[GUARD..], &expected);
        }
    }
}
