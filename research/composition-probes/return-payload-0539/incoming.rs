// Constructor screen. One ordinary sorted-column exchange or the inverse map
// in occurrence coordinates. No production queue, writer or MTF changes.
#![forbid(unsafe_code)]
#[path = "fixture.rs"]
mod fixture;
use fixture::Block;
use std::{hint::black_box, time::Instant};

type Events = Vec<[u8; 2]>;
fn events(b: &Block) -> Events {
    let mut letter = vec![256u16; b.m as usize];
    let mut src = 0;
    for (a, &len) in b.thin.iter().enumerate() {
        for _ in 0..len {
            let rank = b.q[src] as usize;
            assert_eq!(std::mem::replace(&mut letter[rank], a as u16), 256);
            src += 1;
        }
    }
    let mut breaks = vec![false; letter.len() + 1];
    let mut thick = 0;
    for &[i, _, wb] in &b.strips {
        breaks[(i - thick) as usize] = true;
        thick += wb >> 8;
    }
    let mut ev = vec![];
    let mut i = 0;
    while i < letter.len() {
        let mut j = i + 1;
        while j < letter.len() && !breaks[j] && letter[i] == letter[j] {
            j += 1
        }
        assert!(letter[i] < 256 && j - i <= 16);
        ev.push([letter[i] as u8, (j - i) as u8]);
        i = j;
    }
    ev
}

const C: usize = 256;
const NIL: usize = usize::MAX;
struct Pool {
    begin: [usize; 256],
    tail: [usize; 256],
    // Next unused slot, exclusive bound of active chunk.
    p: [usize; 256],
    end: [usize; 256],
    chunks: Vec<[usize; 3]>, // next, length, rank origin (forward)
    cut: Vec<usize>,         // retained offset for each 16-bit name window
    lo: Vec<u16>,
    wide: Vec<u32>,
    links: Vec<u32>,
    m: usize,
}
impl Pool {
    fn new() -> Self {
        Self {
            begin: [NIL; 256],
            tail: [NIL; 256],
            p: [0; 256],
            end: [0; 256],
            chunks: Vec::with_capacity(8192),
            cut: Vec::with_capacity(32),
            lo: vec![0; 1 << 20],
            wide: vec![0; 1 << 20],
            links: vec![0; 1 << 20],
            m: 0,
        }
    }
    fn close(&mut self, a: usize) {
        if self.end[a] != 0 {
            let k = self.tail[a];
            self.chunks[k][1] = self.p[a] - k * C;
            self.end[a] = 0;
            self.p[a] = 0;
        }
    }
    fn seal(&mut self) {
        for a in 0..256 {
            self.close(a);
        }
    }
    #[inline(never)]
    fn fresh<const G: usize>(&mut self, a: usize, i: usize, base: usize) -> usize {
        let k = self.chunks.len();
        if G == 2 && k != 0 && k % (65536 / C) == 0 {
            self.seal();
            self.cut.push(i);
        } else {
            self.close(a);
        }
        if self.begin[a] == NIL {
            self.begin[a] = k;
        } else {
            self.chunks[self.tail[a]][0] = k;
        }
        self.tail[a] = k;
        self.chunks.push([NIL, 0, base]);
        // Reserve a physical guard only on scattered stores. An inverse
        // write advances monotonically and can overlap uncommitted lanes.
        self.end[a] = k * C + C - if G == 0 { 16 } else { 0 };
        k * C
    }
    #[inline(always)]
    fn build<const G: usize>(&mut self, ev: &[[u8; 2]]) {
        self.begin.fill(NIL);
        self.tail.fill(NIL);
        self.chunks.clear();
        self.cut.clear();
        self.cut.push(0);
        self.end.fill(0);
        self.p.fill(0);
        let (mut i, mut base) = (0usize, 0usize);
        for &[a, w] in ev {
            let (a, w) = (a as usize, w as usize);
            if G == 0 && i + w > base + 65536 {
                self.seal();
                base = i;
            }
            let mut x = self.p[a];
            if x + w > self.end[a] {
                x = self.fresh::<G>(a, i, base);
            }
            self.p[a] = x + w;
            if G == 1 {
                let values: [u32; 16] = std::array::from_fn(|j| x as u32 + j as u32);
                self.wide[i..i + 16].copy_from_slice(&values);
            } else {
                let (dst, v) = if G == 0 {
                    (x, (i - base) as u16)
                } else {
                    (i, x as u16)
                };
                let values: [u16; 16] = std::array::from_fn(|j| v.wrapping_add(j as u16));
                self.lo[dst..dst + 16].copy_from_slice(&values);
            }
            i += w;
        }
        self.m = i;
        self.seal();
        self.cut.push(i);
    }
    fn id<const G: usize>(&self, i: usize) -> usize {
        if G == 1 {
            self.wide[i] as usize
        } else {
            let epoch = self.cut.partition_point(|&v| v <= i) - 1;
            (epoch << 16) | self.lo[i] as usize
        }
    }
    #[inline(always)]
    fn wire<const G: usize>(&mut self, b: &Block) -> (u32, usize, usize) {
        let slots = if G == 0 {
            self.m
        } else {
            self.chunks.len() * C
        };
        let bits = (usize::BITS - (slots - 1).leading_zeros()).max(1);
        assert!((b.words.len() as u32) < (u32::MAX >> bits));
        let mut k = 0;
        let mut band = 0;
        let mut slices = 0;
        for &mut_head in &self.begin {
            let mut h = mut_head;
            while h != NIL {
                let [next, len, origin] = self.chunks[h];
                let mut x = C * h;
                let end = x + len;
                while x < end {
                    let [stop, d, c] = b.bands[band];
                    let start = if band == 0 {
                        0
                    } else {
                        b.bands[band - 1][0] as usize
                    };
                    let at = d as usize + k - start;
                    let mut n = (end - x).min(stop as usize - k);
                    let tag = c << bits;
                    if G == 0 {
                        for (dst, &v) in self.links[at..at + n].iter_mut().zip(&self.lo[x..x + n]) {
                            *dst = tag | (origin as u32 + u32::from(v));
                        }
                    } else if G == 1 {
                        for (d, &v) in self.links[x..x + n].iter_mut().zip(&self.wide[at..at + n]) {
                            *d = tag | v;
                        }
                    } else {
                        let epoch = self.cut.partition_point(|&v| v <= at) - 1;
                        n = n.min(self.cut[epoch + 1] - at);
                        let t = tag | ((epoch as u32) << 16);
                        for (d, &v) in self.links[x..x + n].iter_mut().zip(&self.lo[at..at + n]) {
                            *d = t | u32::from(v);
                        }
                    }
                    x += n;
                    k += n;
                    band += usize::from(k == stop as usize);
                    slices += 1;
                }
                h = next;
            }
        }
        assert_eq!((k, band), (self.m, b.bands.len()));
        (
            bits,
            if G == 0 {
                b.root as usize
            } else {
                self.id::<G>(b.root as usize)
            },
            slices,
        )
    }
    fn verify<const G: usize>(&self, b: &Block, (bits, root, _): (u32, usize, usize)) {
        if G == 0 {
            assert_eq!(root, b.root as usize);
            assert_eq!(bits, b.bits);
            assert!(&self.links[..self.m] == &b.edges);
            return;
        }
        let mut seen = vec![false; C * self.chunks.len()];
        let mut cursor = 0;
        for a in 0..256 {
            let start = cursor;
            let mut h = self.begin[a];
            while h != NIL {
                let [next, len, _] = self.chunks[h];
                for x in C * h..C * h + len {
                    assert_eq!(self.id::<G>(b.q[cursor] as usize), x);
                    assert!(!std::mem::replace(&mut seen[x], true));
                    cursor += 1;
                }
                h = next;
            }
            assert_eq!(cursor - start, b.thin[a] as usize);
        }
        assert_eq!(cursor, self.m);
        for (i, &e) in b.edges.iter().enumerate() {
            let y = (e & ((1 << b.bits) - 1)) as usize;
            let w = e >> b.bits;
            let edge = self.links[self.id::<G>(y)];
            assert_eq!(edge, (self.id::<G>(i) as u32) | (w << bits));
        }
        let mut x = root;
        for _ in 0..self.m {
            assert!(std::mem::take(&mut seen[x]));
            x = (self.links[x] & ((1 << bits) - 1)) as usize;
        }
        assert_eq!(x, root);
        assert!(seen.iter().all(|&v| !v));
    }
}
type Key = (u32, usize, usize);
macro_rules! kernel {
    ($name:ident, $mix:ident, $n:expr) => {
        #[inline(never)]
        fn $name(p: &mut Pool, v: &Events) {
            p.build::<$n>(v)
        }
        #[inline(never)]
        fn $mix(p: &mut Pool, b: &Block) -> Key {
            p.wire::<$n>(b)
        }
    };
}
kernel!(front0, link0, 0);
kernel!(front1, link1, 1);
kernel!(front2, link2, 2);
fn main() {
    let blocks = fixture::load();
    let rounds = std::env::args().nth(2).unwrap().parse::<usize>().unwrap();
    let mut pool = Pool::new();
    println!(
        "id,round,arm,m,runs,bands,chunks,words,bits,root,slices,slots,aux,pages,epochs,front,wire"
    );
    for (i, b) in blocks.iter().enumerate() {
        let ev = events(b);
        for r in 0..rounds {
            for j in 0..3 {
                let k = (j + i + r) % 3;
                let g = if r % 2 == 0 { k } else { 2 - k };
                let (front, link): (fn(&mut Pool, &Events), fn(&mut Pool, &Block) -> Key) = match g
                {
                    0 => (front0, link0),
                    1 => (front1, link1),
                    _ => (front2, link2),
                };
                let t = Instant::now();
                front(black_box(&mut pool), black_box(&ev));
                let u = Instant::now();
                let key = link(black_box(&mut pool), black_box(b));
                let end = Instant::now();
                match g {
                    0 => pool.verify::<0>(b, key),
                    1 => pool.verify::<1>(b, key),
                    _ => pool.verify::<2>(b, key),
                }
                let slots = if g == 0 {
                    pool.m
                } else {
                    pool.chunks.len() * C
                };
                let aux = if g == 0 {
                    pool.chunks.len() * C * 2
                } else {
                    (pool.m + 16) * if g == 1 { 4 } else { 2 }
                };
                let pages = 4 * slots + aux + pool.chunks.len() * 24 + pool.cut.len() * 8;
                println!(
                    "{i},{r},{g},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    pool.m,
                    ev.len(),
                    b.bands.len(),
                    pool.chunks.len(),
                    b.words.len(),
                    key.0,
                    key.1,
                    key.2,
                    slots,
                    aux,
                    pages,
                    pool.cut.len() - 1,
                    (u - t).as_nanos(),
                    (end - u).as_nanos()
                );
            }
        }
    }
}
