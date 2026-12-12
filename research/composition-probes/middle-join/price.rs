//! Timing after the stream of interval deposits is granted.
#![forbid(unsafe_code)]
use mibz2::{crc, rle, Kernels};
use std::{
    hint::black_box,
    io::{BufReader, Read},
    time::Instant,
};
const NATIVE: usize = 0;
const IMMEDIATE: usize = 1;
const GATHER: usize = 2;
const SPAN: usize = 3;
const ORDERS: [[usize; 4]; 4] = [[0, 1, 3, 2], [1, 2, 0, 3], [2, 3, 1, 0], [3, 0, 2, 1]];
const SLOTS: usize = 1 << 18;
const MASK: u32 = (SLOTS - 1) as u32;
const NONE: u32 = u32::MAX;
const PRIVATE: u32 = 0xfffc0000;
#[derive(Clone, Copy)]
struct Event {
    x: u32,
    w: u32,
    h: u32,
    op: u32,
}

struct Grant {
    events: Vec<Event>,
    slots: [usize; 4],
    text: Vec<u8>,
    raw: Vec<u8>,
    count: usize,
    crc: u32,
}
fn u(f: &mut impl Read) -> u32 {
    let mut b = [0; 4];
    f.read_exact(&mut b).unwrap();
    u32::from_le_bytes(b)
}
fn get(f: &mut impl Read, n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    f.read_exact(&mut b).unwrap();
    b
}
impl Grant {
    fn load(f: &mut impl Read, index: usize) -> Self {
        assert_eq!(u(f) as usize, index);
        let n = u(f) as usize;
        let crc = u(f);
        let count = u(f) as usize;
        let entries = u(f) as usize;
        let size = u(f) as usize;
        let slots = std::array::from_fn(|_| u(f) as usize);
        assert_eq!(count, slots.iter().sum::<usize>());
        let mut seen = vec![false; SLOTS];
        let mut target = vec![false; SLOTS];
        let mut words = vec![false; 1 << 16];
        let mut offset = 0;
        let mut mass = 0;
        let events = (0..entries)
            .map(|_| {
                let (x, w, h, op) = (u(f), u(f), u(f), u(f));
                assert!(h < PRIVATE && w > 0 && (op >> 21) > 0);
                assert_eq!((op & 0x1fffff) as usize, offset);
                offset += (op >> 21) as usize;
                assert!(!std::mem::replace(&mut words[(h >> 16) as usize], true));
                for j in 0..w {
                    assert_eq!((h + j) >> 16, h >> 16);
                    assert!(!std::mem::replace(&mut seen[(x + j) as usize], true));
                    assert!(!std::mem::replace(
                        &mut target[((h + j) & MASK) as usize],
                        true
                    ));
                }
                mass += (w as usize) * ((op >> 21) as usize);
                Event { x, w, h, op }
            })
            .collect();
        assert_eq!((offset, mass), (size, n));
        assert!(seen == target);
        for (x, val) in seen.into_iter().enumerate() {
            assert_eq!(val, (x & 65535) < slots[x >> 16]);
        }
        let text = get(f, size);
        let raw = get(f, n);
        Self {
            events,
            slots,
            text,
            raw,
            count,
            crc,
        }
    }
}
struct Buffers {
    h: Vec<u32>,
    k: Vec<u32>,
    desc: Vec<u32>,
    text: Vec<u8>,
    raw: Vec<u8>,
    out: Vec<u8>,
}
impl Buffers {
    fn new() -> Self {
        Self {
            h: vec![NONE; SLOTS],
            k: vec![NONE; SLOTS],
            desc: vec![0; 1 << 16],
            text: vec![0; 1 << 21],
            raw: vec![0; 900_000],
            out: Vec::with_capacity(900_000),
        }
    }
}

#[inline(never)]
fn make<const MODE: usize>(g: &Grant, m: &mut Buffers) {
    let h = &mut m.h;
    let k = &mut m.k;
    h.fill(NONE);
    if MODE == IMMEDIATE {
        k.fill(NONE);
    }
    m.text[..g.text.len()].copy_from_slice(&g.text);
    for &Event { x, w, h: value, op } in &g.events {
        m.desc[(value >> 16) as usize] = op;
        if MODE == IMMEDIATE {
            for j in 0..w {
                let src = (x + j) as usize;
                let answer = value + j;
                let y = (answer & MASK) as usize;
                h[src] = answer;
                let origin = k[src];
                if origin != NONE {
                    k[origin as usize] = answer;
                }
                if h[y] < PRIVATE {
                    k[src] = h[y];
                } else {
                    k[y] = src as u32;
                }
            }
        } else {
            for (j, dst) in h[x as usize..(x + w) as usize].iter_mut().enumerate() {
                *dst = value + j as u32;
            }
        }
    }
}

#[inline(never)]
fn after<const MODE: usize>(g: &Grant, h: &[u32], k: &mut [u32]) {
    if MODE == GATHER {
        for (bank, &len) in g.slots.iter().enumerate() {
            let start = bank << 16;
            for x in start..start + len {
                k[x] = h[(h[x] & MASK) as usize];
            }
        }
    } else if MODE == SPAN {
        for &Event { x, w, h: v, .. } in &g.events {
            let y = (v & MASK) as usize;
            k[x as usize..(x + w) as usize].copy_from_slice(&h[y..y + w as usize]);
        }
    }
}
#[inline(always)]
fn write(word: u32, desc: &[u32], text: &[u8], raw: &mut [u8], off: &mut usize) {
    let code = desc[(word >> 16) as usize];
    let start = (code & 0x1fffff) as usize;
    let n = (code >> 21) as usize;
    raw[*off..*off + n].copy_from_slice(&text[start..start + n]);
    *off += n;
}

#[inline(never)]
fn walk<const SQUARE: bool>(
    seed: u32,
    route: &[u32],
    n: usize,
    desc: &[u32],
    text: &[u8],
    raw: &mut [u8],
) -> usize {
    let mut off = 0;
    write(seed, desc, text, raw, &mut off);
    let mut x = if SQUARE { 0 } else { seed & MASK };
    let mut y = seed & MASK;
    for _ in 0..(n - 1) / 2 {
        let a = route[x as usize];
        if !SQUARE {
            y = a & MASK;
        }
        let b = route[y as usize];
        if SQUARE {
            x = a & MASK;
            y = b & MASK;
        } else {
            x = b & MASK;
        }
        write(a, desc, text, raw, &mut off);
        write(b, desc, text, raw, &mut off);
    }
    if n % 2 == 0 {
        write(route[x as usize], desc, text, raw, &mut off);
    }
    off
}

fn cost<const MODE: usize>(
    g: &Grant,
    m: &mut Buffers,
    kern: Kernels,
    expected: &[u8],
    warm: bool,
) -> [u128; 4] {
    let a = Instant::now();
    make::<MODE>(g, m);
    let b = Instant::now();
    after::<MODE>(g, &m.h, &mut m.k);
    let c = Instant::now();
    let raw = if MODE == NATIVE {
        walk::<false>(m.h[0], &m.h, g.count, &m.desc, &m.text, &mut m.raw)
    } else {
        walk::<true>(m.h[0], &m.k, g.count, &m.desc, &m.text, &mut m.raw)
    };
    let d = Instant::now();
    m.out.clear();
    rle::unrle(&m.raw[..raw], &mut m.out, kern).unwrap();
    let check = black_box(crc::crc32(&m.out, kern));
    let e = Instant::now();
    assert_eq!(check, g.crc);
    assert!(m.raw[..raw] == g.raw && m.out.as_slice() == expected);
    if warm {
        for &Event { x, w, h, op } in &g.events {
            assert_eq!(m.desc[(h >> 16) as usize], op);
            for j in 0..w {
                assert_eq!(m.h[(x + j) as usize], h + j);
                if MODE != NATIVE {
                    assert_eq!(m.k[(x + j) as usize], m.h[((h + j) & MASK) as usize]);
                }
            }
        }
    }
    [
        (b - a).as_nanos(),
        (c - b).as_nanos(),
        (d - c).as_nanos(),
        (e - d).as_nanos(),
    ]
}
fn main() {
    let mut args = std::env::args().skip(1);
    let mut f = BufReader::new(std::fs::File::open(args.next().unwrap()).unwrap());
    let truth = std::fs::read(args.next().unwrap()).unwrap();
    assert_eq!(truth.len(), 209700196);
    let mut m = Buffers::new();
    let kern = Kernels::detect();
    let (mut at, mut count, mut words, mut spelling) = (0, 0, 0, 0);
    println!("block rep pos mode make after walk check");
    for block in 0..431 {
        let g = Grant::load(&mut f, block);
        count += g.count;
        words += g.events.len();
        spelling += g.text.len();
        let mut decoded = vec![];
        rle::unrle_scalar(&g.raw, &mut decoded, 0).unwrap();
        let expected = &truth[at..at + decoded.len()];
        assert!(expected == decoded);
        at += decoded.len();
        let mut run = |mode, warm| match mode {
            NATIVE => cost::<NATIVE>(&g, &mut m, kern, expected, warm),
            IMMEDIATE => cost::<IMMEDIATE>(&g, &mut m, kern, expected, warm),
            GATHER => cost::<GATHER>(&g, &mut m, kern, expected, warm),
            SPAN => cost::<SPAN>(&g, &mut m, kern, expected, warm),
            _ => unreachable!(),
        };
        for mode in 0..4 {
            run(mode, true);
        }
        let mut rows = Vec::with_capacity(32);
        for rep in 0..8 {
            for (pos, &mode) in ORDERS[(block + rep) % 4].iter().enumerate() {
                rows.push((rep, pos, mode, run(mode, false)));
            }
        }
        for (rep, pos, mode, [a, b, c, d]) in rows {
            println!("{block} {rep} {pos} {mode} {a} {b} {c} {d}");
        }
    }
    assert_eq!(f.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(
        (count, words, spelling, at),
        (35995092, 5015269, 34406553, 209700196)
    );
}
