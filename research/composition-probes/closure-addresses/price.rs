//! How much is the second lookup worth? Inputs verified outside the clocks.
#![forbid(unsafe_code)]
mod grant;
use grant::{Edge, Grant};
use mibz2::{crc, rle, Kernels};
use std::{hint::black_box, time::Instant};

const INDEX: usize = 0;
const UNIT: usize = 1;
const WIDE: usize = 2;
const MASK: u32 = (1 << 17) - 1;
const Q: usize = 16;
const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

struct Aligned<T> {
    data: Vec<T>,
    begin: usize,
    count: usize,
}
impl<T: Default + Copy> Aligned<T> {
    fn new(count: usize) -> Self {
        let width = std::mem::size_of::<T>();
        let data = vec![T::default(); count + 64 / width];
        let begin = ((64 - ((data.as_ptr() as usize) & 63)) & 63) / width;
        assert_eq!((data[begin..].as_ptr() as usize) & 63, 0);
        Self { data, begin, count }
    }
    fn buf(&mut self) -> &mut [T] {
        &mut self.data[self.begin..self.begin + self.count]
    }
}

struct Memory {
    text: Aligned<u8>,
    descriptor: Aligned<u32>,
    links: Aligned<u32>,
    wide: Aligned<u64>,
    raw: Vec<u8>,
    out: Vec<u8>,
}

impl Memory {
    fn new(mode: usize) -> Self {
        Self {
            text: Aligned::new(32768 * Q),
            descriptor: Aligned::new(32768),
            links: Aligned::new(if mode == WIDE { 0 } else { 131072 }),
            wide: Aligned::new(if mode == WIDE { 131072 } else { 0 }),
            raw: vec![0; 900000],
            out: Vec::with_capacity(900000),
        }
    }
}

#[inline(never)]
fn pack<const MODE: usize>(g: &Grant, text: &mut [u8], desc: &mut [u32]) {
    let mut off = 0;
    if MODE == UNIT {
        let mut units = 0;
        for (i, &len) in g.lengths.iter().enumerate() {
            let dst = units * Q;
            desc[i] = units as u32;
            text[dst] = len;
            let n = len as usize;
            text[dst + 1..dst + 1 + n].copy_from_slice(&g.text[off..off + n]);
            units += 1 + n / Q;
            off += n;
        }
        assert!(units <= 32768);
    } else {
        for (i, &len) in g.lengths.iter().enumerate() {
            desc[i] = off as u32 | ((len as u32) << 24);
            off += len as usize;
        }
        text[..off].copy_from_slice(&g.text);
    }
}

#[inline(never)]
fn link<const MODE: usize, const POWER: usize>(
    g: &Grant,
    desc: &[u32],
    links: &mut [u32],
    wide: &mut [u64],
) -> [u32; 2] {
    for (i, &Edge { word, next }) in g.edges.iter().enumerate() {
        let to = if POWER == 1 {
            next
        } else {
            g.edges[next as usize].next
        };
        match MODE {
            INDEX => links[i] = to | (word << 17),
            UNIT => links[i] = to | (desc[word as usize] << 17),
            WIDE => wide[i] = u64::from(to) | (u64::from(desc[word as usize]) << 32),
            _ => unreachable!(),
        }
    }
    [g.root, g.edges[g.root as usize].next]
}

#[inline(never)]
fn walk<const MODE: usize, const POWER: usize>(
    m: usize,
    mut cursor: [u32; 2],
    text: &[u8],
    desc: &[u32],
    links: &[u32],
    wide: &[u64],
    raw: &mut [u8],
) -> (usize, [u32; 2]) {
    let mut written = 0;
    for i in 0..m {
        let x = &mut cursor[i % POWER];
        let v = if MODE == WIDE {
            let step = wide[*x as usize];
            *x = step as u32;
            (step >> 32) as u32
        } else {
            let step = links[*x as usize];
            *x = step & MASK;
            let code = step >> 17;
            if MODE == INDEX {
                desc[code as usize]
            } else {
                code
            }
        };
        let (start, n) = if MODE == UNIT {
            let off = (v as usize) * Q;
            (off + 1, text[off] as usize)
        } else {
            ((v & 0xff_ffff) as usize, (v >> 24) as usize)
        };
        raw[written..written + n].copy_from_slice(&text[start..start + n]);
        written += n;
    }
    (written, cursor)
}
fn cost<const MODE: usize, const POWER: usize>(
    g: &Grant,
    m: &mut Memory,
    k: Kernels,
    truth: &[u8],
    warm: bool,
) -> [u128; 4] {
    let text = m.text.buf();
    let desc = m.descriptor.buf();
    let links = m.links.buf();
    let wide = m.wide.buf();
    let raw = &mut m.raw;
    let out = &mut m.out;
    let a = Instant::now();
    pack::<MODE>(g, text, desc);
    let b = Instant::now();
    let start = link::<MODE, POWER>(g, desc, links, wide);
    let c = Instant::now();
    let (used, cursor) = walk::<MODE, POWER>(g.edges.len(), start, text, desc, links, wide, raw);
    let d = Instant::now();
    out.clear();
    rle::unrle(&raw[..used], out, k).unwrap();
    let check = black_box(crc::crc32(out, k));
    let e = Instant::now();
    assert_eq!(check, g.crc);
    assert!(raw[..used] == g.raw && out.as_slice() == truth);
    for i in 0..POWER {
        assert_eq!(cursor[i], start[(g.edges.len() + i) % POWER]);
    }
    if warm {
        let mut offset = 0;
        for (i, &length) in g.lengths.iter().enumerate() {
            let n = length as usize;
            let first = if MODE == UNIT {
                let dst = (desc[i] as usize) * Q;
                assert_eq!(text[dst], length);
                dst + 1
            } else {
                assert_eq!(desc[i], offset as u32 | ((length as u32) << 24));
                offset
            };
            assert!(text[first..first + n] == g.text[offset..offset + n]);
            offset += n;
        }
        for (i, &Edge { word, next }) in g.edges.iter().enumerate() {
            let t = if POWER == 1 {
                next
            } else {
                g.edges[next as usize].next
            };
            let address = desc[word as usize];
            if MODE == WIDE {
                assert_eq!((wide[i] as u32, (wide[i] >> 32) as u32), (t, address));
            } else {
                assert_eq!(
                    (links[i] & MASK, links[i] >> 17),
                    (t, if MODE == INDEX { word } else { address })
                );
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

fn batch<const POWER: usize>(
    g: &Grant,
    m: &mut [Memory; 3],
    k: Kernels,
    truth: &[u8],
    block: usize,
) {
    let mut run = |mode: usize, warm| match mode {
        INDEX => cost::<INDEX, POWER>(g, &mut m[INDEX], k, truth, warm),
        UNIT => cost::<UNIT, POWER>(g, &mut m[UNIT], k, truth, warm),
        WIDE => cost::<WIDE, POWER>(g, &mut m[WIDE], k, truth, warm),
        _ => unreachable!(),
    };
    for mode in 0..3 {
        run(mode, true);
    }
    let mut rows = Vec::with_capacity(18);
    for pass in 0..6 {
        let order = (block + pass) % 6;
        for (pos, &mode) in ORDERS[order].iter().enumerate() {
            let times = run(mode, false);
            rows.push((pass, order, pos, mode, times));
        }
    }
    for (pass, order, pos, mode, [a, b, c, d]) in rows {
        println!("{block} {POWER} {pass} {order} {pos} {mode} {a} {b} {c} {d}");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap();
    let truth = std::fs::read(args.next().unwrap()).unwrap();
    assert_eq!(truth.len(), 209700196);
    let k = Kernels::detect();
    let mut m = std::array::from_fn(|i| Memory::new(i));
    let mut consumed = 0;
    println!("block power pass order position mode pack link walk deliver");
    grant::each(&dir, |block, g| {
        let mut expected = Vec::new();
        rle::unrle_scalar(&g.raw, &mut expected, 0).unwrap();
        assert!(expected.as_slice() == &truth[consumed..consumed + expected.len()]);
        consumed += expected.len();
        batch::<1>(&g, &mut m, k, &expected, block);
        batch::<2>(&g, &mut m, k, &expected, block);
    });
    assert_eq!(consumed, truth.len());
}
