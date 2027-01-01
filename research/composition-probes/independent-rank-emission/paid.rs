//! Paid E2 recognizer. This kernel is offline and never handles unvalidated input.
#![forbid(unsafe_code)]
use crate::{
    open::Direct,
    specimen::{blocks, Block},
    Kernels,
};
use std::{hint::black_box, path::Path, time::Instant};

#[derive(Default)]
struct Work {
    edges: Vec<u32>,
    slots: Vec<[u8; 16]>,
    lens: Vec<u8>,
}

fn anchors(b: &Block) -> [usize; 96] {
    std::array::from_fn(|i| (b.root + i * b.m / 96) % b.m)
}

impl Work {
    fn reset(&mut self, b: &Block) {
        self.edges.clone_from(&b.links);
        self.slots.clone_from(&b.slots);
        self.lens.clone_from(&b.lens);
    }

    #[inline(never)]
    fn fold(&mut self, b: &Block) -> usize {
        let bits = b.bits;
        let limit = ((u32::MAX >> bits) as usize).min(65535);
        let mask = (1u32 << bits) - 1;
        let edges = &mut self.edges;
        let pins = anchors(b);
        let initial = pins.map(|x| std::mem::replace(&mut edges[x], u32::MAX));
        let mut memo = [u32::MAX; 256];
        let mut hidden = 0;
        'bands: for &(dst, span, c) in &b.bands {
            if c == 0 || c >= 256 || span < 4 {
                continue;
            }
            let mut x = dst;
            while x + 4 <= dst + span {
                let a = &edges[x..x + 4];
                // Endpoint screen. Explicitly confirm the middle too, and reject any edited code.
                let v = a[0];
                if v >> bits != c as u32
                    || a[3] != v + 3
                    || a[1] != v + 1
                    || a[2] != v + 2
                    || (a[3] >> bits) != c as u32
                {
                    x += 1;
                    continue;
                }
                let y = (v & mask) as usize;
                let [s0, s1, s2, s3]: [u32; 4] = edges[y..y + 4].try_into().unwrap();
                let t = s0 >> bits;
                if t >= c as u32 || (((s1 ^ s0) | (s2 ^ s0) | (s3 ^ s0)) >> bits) != 0 {
                    x += 1;
                    continue;
                }
                let saved = &mut memo[t as usize];
                if (*saved >> 16) as usize != c {
                    if self.lens.len() == limit {
                        break 'bands;
                    }
                    *saved = ((c as u32) << 16) | self.lens.len() as u32;
                    let mut slot = [0; 16];
                    slot[0] = c as u8;
                    slot[1] = t as u8;
                    self.slots.push(slot);
                    self.lens.push(2);
                }
                let prefix = (*saved & 65535) << bits;
                edges[x..x + 4].copy_from_slice(&[s0, s1, s2, s3].map(|s| prefix | (s & mask)));
                x += 4;
                hidden += 4;
            }
        }
        for (x, link) in pins.into_iter().zip(initial) {
            edges[x] = link;
        }
        hidden
    }

    fn verify(&self, b: &Block, hidden: usize, dst: &[u8]) {
        let mut x = b.root;
        let mut at = 0;
        let mut original = b.root;
        let mut seen = vec![false; b.m];
        let mut skipped = 0;
        for _ in 0..b.m - hidden {
            assert!(!std::mem::replace(&mut seen[x], true));
            assert_eq!(original, x);
            let code = (self.edges[x] >> b.bits) as usize;
            let bytes = if code < b.lens.len() {
                assert_eq!(b.code(x), code);
                original = b.target(x);
                b.word(code)
            } else {
                let y = b.target(x);
                assert!(b.code(x) < 256 && b.code(y) < 256);
                let pair = &self.slots[code][..self.lens[code] as usize];
                assert_eq!(pair, [b.code(x) as u8, b.code(y) as u8]);
                skipped += 1;
                original = b.target(y);
                pair
            };
            assert_eq!(&dst[at..at + bytes.len()], bytes);
            at += bytes.len();
            x = self.edges[x] as usize & ((1 << b.bits) - 1);
        }
        assert_eq!((original, x, at, skipped), (b.root, b.root, b.end, hidden));
        assert!(anchors(b).iter().all(|&a| seen[a]));
    }
}

pub fn run() {
    let args: Vec<_> = std::env::args().collect();
    let all = blocks(Path::new(&args[1]));
    let k = Kernels::detect();
    let mut work = Work::default();
    let mut arena = Direct::default();
    let mut dst = Vec::new();
    let mut links = Vec::new();
    println!("layout cell round order blocks visits hidden slots direct_ns fold_ns bytes");
    for r in 0..=8 {
        let (mut visits, mut hidden, mut slots, mut bytes) = (0, 0, 0, 0);
        let (mut direct_ns, mut fold_ns) = (0, 0);
        for b in &all {
            let mut delta = None;
            dst.resize(b.end, 0);
            let mut crc = None;
            for w in 0..2 {
                if w == (r & 1) {
                    links.clone_from(&b.links);
                    let t = Instant::now();
                    let sum = arena.emit(black_box(b), &mut links, &mut dst, k);
                    direct_ns += t.elapsed().as_nanos();
                    crc = Some(black_box(sum));
                } else {
                    work.reset(b);
                    let t = Instant::now();
                    let removed = black_box(work.fold(black_box(b)));
                    fold_ns += t.elapsed().as_nanos();
                    delta = Some(removed);
                }
            }
            let d = delta.unwrap();
            work.verify(b, d, &dst);
            assert_eq!(crc, Some(crate::crc::crc32(&dst, k)));
            visits += b.m;
            hidden += d;
            slots += work.lens.len() - b.lens.len();
            bytes += b.end;
        }
        println!(
            "{} {} {r} {} {} {visits} {hidden} {slots} {direct_ns} {fold_ns} {bytes}",
            args[2],
            args[3],
            r & 1,
            all.len()
        );
    }
}
