//! Local pricing after the common rank grant. No file loading inside the clocks.
#![forbid(unsafe_code)]
mod program;
use mibz2::{crc, rle, Kernels};
use program::{Grant, MASK, PLAIN};
use std::{hint::black_box, time::Instant};

const LINE: usize = 0;
const STRIDE: usize = 1;
const GROUP: usize = 2;
const TAGS: usize = 1 << 19;
const HEADS: usize = 1 << 16;
const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

struct Aligned {
    data: Vec<u32>,
    begin: usize,
}
impl Aligned {
    fn new(len: usize) -> Self {
        let data = vec![0u32; len + 15];
        let begin = (16 - ((data.as_ptr() as usize / 4) & 15)) & 15;
        assert_eq!((data[begin..].as_ptr() as usize) & 63, 0);
        Self { data, begin }
    }
    fn get(&mut self) -> &mut [u32] {
        let len = self.data.len() - 15;
        &mut self.data[self.begin..self.begin + len]
    }
}

struct Memory {
    body: Aligned,
    spells: Aligned,
    names: Aligned,
    raw: Vec<u8>,
    out: Vec<u8>,
}
impl Memory {
    fn new(line: bool) -> Self {
        Self {
            body: Aligned::new(TAGS),
            spells: Aligned::new(if line { 0 } else { HEADS }),
            names: Aligned::new(TAGS),
            raw: vec![0; 900003],
            out: Vec::with_capacity(900000),
        }
    }
}

#[inline(always)]
fn spell<const MODE: usize>(name: u32) -> usize {
    match MODE {
        LINE => (((name & PLAIN) & !15) | (name >> 30)) as usize,
        STRIDE => (name >> 16) as usize,
        GROUP => ((name >> 16) as u16).rotate_right(3) as usize,
        _ => unreachable!(),
    }
}

#[inline(always)]
fn position<const MODE: usize>(id: u32) -> usize {
    (id & if MODE == LINE { PLAIN } else { MASK }) as usize
}

#[inline(never)]
fn assign<const MODE: usize>(words: &[u32], tags: &mut [u32], values: &mut [u32]) {
    if MODE == LINE {
        let mut head = [0u32; 4];
        let (mut count, mut used, mut base) = (0usize, 0usize, 0usize);
        for (i, &word) in words.iter().enumerate() {
            let mut j = 0;
            while j < count && head[j] != word {
                j += 1;
            }
            if j == 4 || used + count + usize::from(j == count) >= 16 {
                base += 16;
                count = 0;
                used = 0;
                j = 0;
            }
            if j == count {
                head[count] = word;
                values[base + j] = word;
                count += 1;
            }
            tags[i] = (base + 15 - used) as u32 | ((j as u32) << 30);
            used += 1;
        }
    } else {
        // Eligibility and the 13-bit bound are checked in geometry and on the warm run.
        let mut last = 0;
        let mut high = 0u32;
        for (i, &word) in words.iter().enumerate() {
            let reset = i & 65535 == 0;
            if reset || word != last {
                high = if reset { 0 } else { high + (1 << 19) };
                values[spell::<MODE>(high | (i as u32))] = word;
                last = word;
            }
            tags[i] = high | (i as u32);
        }
    }
}

#[inline(never)]
fn relink<const MODE: usize>(
    tags: &[u32],
    next: &[u32],
    links: &mut [u32],
    roots: [u32; 2],
) -> [u32; 2] {
    for (i, &to) in next.iter().enumerate() {
        let slot = if MODE == LINE {
            position::<MODE>(tags[i])
        } else {
            i
        };
        links[slot] = tags[to as usize];
    }
    roots.map(|r| tags[r as usize])
}

#[inline(never)]
fn walk<const MODE: usize, const POWER: usize>(
    links: &[u32],
    words: &[u32],
    mut cursor: [u32; 2],
    k: usize,
    raw: &mut [u8],
) -> (usize, [u32; 2]) {
    let mut at = 0;
    for i in 0..k {
        let name = cursor[i % POWER];
        let bits = words[spell::<MODE>(name)];
        cursor[i % POWER] = links[position::<MODE>(name)];
        raw[at..at + 4].copy_from_slice(&bits.to_le_bytes());
        at += (bits >> 24) as usize;
    }
    (at, cursor)
}

fn check_live<const MODE: usize, const POWER: usize>(
    g: &Grant,
    names: &[u32],
    links: &[u32],
    words: &[u32],
    start: [u32; 2],
) {
    let mut num = 0;
    for (i, &w) in g.spelling.iter().enumerate() {
        if MODE == LINE {
            assert_eq!(names[i], g.names[i]);
        } else {
            if i % 65536 == 0 {
                num = 0;
            } else if g.spelling[i - 1] != w {
                num += 1;
            }
            assert!(num < 8192);
            assert_eq!(names[i], i as u32 | (num << 19));
        }
        let index = position::<MODE>(names[i]);
        let target = links[index];
        assert_eq!(target, names[g.edge[POWER - 1][i] as usize]);
        assert_eq!(words[spell::<MODE>(names[i])], w);
        if MODE == LINE {
            assert_eq!(target, g.exact[POWER - 1].storage[index]);
        }
    }
    if MODE == LINE {
        assert_eq!(start, g.exact[POWER - 1].start);
    }
}

fn cost<const MODE: usize, const POWER: usize>(
    g: &Grant,
    m: &mut Memory,
    k: Kernels,
    truth: &[u8],
    warm: bool,
) -> [u128; 4] {
    let links = m.body.get();
    let values = m.spells.get();
    let tags = m.names.get();
    let raw = &mut m.raw;
    let out = &mut m.out;
    let a = Instant::now();
    if MODE == LINE {
        assign::<MODE>(&g.spelling, tags, links);
    } else {
        assign::<MODE>(&g.spelling, tags, values);
    }
    let b = Instant::now();
    let start = relink::<MODE>(tags, &g.edge[POWER - 1], links, g.root);
    let c = Instant::now();
    let words = if MODE == LINE { &*links } else { &*values };
    let (used, cursor) = walk::<MODE, POWER>(links, words, start, g.spelling.len(), raw);
    let d = Instant::now();
    out.clear();
    rle::unrle(&raw[..used], out, k).unwrap();
    let check = black_box(crc::crc32(out, k));
    let e = Instant::now();
    assert_eq!(check, g.exact[0].crc);
    assert!(raw[..used] == g.raw && out.as_slice() == truth);
    for i in 0..POWER {
        assert_eq!(cursor[i], start[(g.spelling.len() + i) % POWER]);
    }
    if warm {
        check_live::<MODE, POWER>(g, tags, links, words, start);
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
        LINE => cost::<LINE, POWER>(g, &mut m[LINE], k, truth, warm),
        STRIDE => cost::<STRIDE, POWER>(g, &mut m[STRIDE], k, truth, warm),
        GROUP => cost::<GROUP, POWER>(g, &mut m[GROUP], k, truth, warm),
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
    let mut m = std::array::from_fn(|i| Memory::new(i == LINE));
    let mut consumed = 0;
    println!("block power pass order position mode assign link walk deliver");
    program::each(&dir, |block, g| {
        let mut expected = Vec::new();
        rle::unrle_scalar(&g.raw, &mut expected, 0).unwrap();
        assert!(expected.as_slice() == &truth[consumed..consumed + expected.len()]);
        consumed += expected.len();
        batch::<1>(&g, &mut m, k, &expected, block);
        batch::<2>(&g, &mut m, k, &expected, block);
    });
    assert_eq!(consumed, truth.len());
}
