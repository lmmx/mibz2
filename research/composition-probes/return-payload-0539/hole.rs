#![forbid(unsafe_code)]
mod fixture;
use fixture::Block;
#[derive(Default)]
struct Out {
    strips: Vec<[u32; 4]>,
    images: Vec<[u32; 2]>,
    index: Vec<u16>,
    bands: Vec<[u32; 4]>,
    payload: Vec<u8>,
    path: Vec<u8>,
    cache: Vec<[u32; 5]>,
    trail: Vec<(usize, u32)>,
    hits: usize,
    crossings: usize,
    scans: usize,
    longest: usize,
}
fn prefix(mut a: [u32; 256]) -> [u32; 256] {
    let mut n = 0;
    for x in &mut a {
        let t = *x;
        *x = n;
        n += t;
    }
    a
}
impl Out {
    #[inline(never)]
    fn make<const SHIFT: usize, const CACHE: bool>(&mut self, b: &Block) {
        let mut y = prefix(b.rows);
        let mut count = [0; 256];
        for &[_, _, wb] in &b.strips {
            count[(wb & 255) as usize] += 1;
        }
        let mut index = prefix(count);
        self.images.resize(b.strips.len(), [0; 2]);
        self.strips.clear();
        self.bands.clear();
        self.payload.clear();
        self.crossings = 0;
        self.scans = 0;
        self.longest = 0;
        self.hits = 0;
        if CACHE {
            self.cache.clear();
            self.cache.resize(b.strips.len(), [0; 5]);
        }
        let mut removed = 0;
        for &[x, rank, wb] in &b.strips {
            let c = (wb & 255) as usize;
            let w = wb >> 8;
            let dest = y[c] + rank;
            self.images[index[c] as usize] = [dest, dest + w];
            self.strips.push([x, x + w, dest, removed]);
            y[c] += w;
            index[c] += 1;
            removed += w;
        }
        self.strips.push([b.n, b.n + 1, 0, removed]);
        assert!(self.strips.len() <= 65535);
        self.index.clear();
        let mut j = 0;
        for x in (0..b.n).step_by(1 << SHIFT) {
            while self.strips[j][1] <= x {
                j += 1;
            }
            self.index.push(j as u16);
        }
        let mut start = 0;
        let mut at = 0;
        let mut a = 0;
        let mut top = b.thin[0];
        for &[end, next] in self.images.iter().chain(std::iter::once(&[b.n, b.n])) {
            while start < end {
                while at == top {
                    a += 1;
                    top += b.thin[a];
                }
                let mut width = (end - start).min(top - at);
                let mut r = start;
                self.path.clear();
                let p = self.payload.len();
                let mut left;
                let mut right;
                self.trail.clear();
                let dst = loop {
                    let mut i = self.index[(r >> SHIFT) as usize] as usize;
                    while self.strips[i][1] <= r {
                        i += 1;
                        self.scans += 1;
                    }
                    let [x, h, y, rem] = self.strips[i];
                    if r < x {
                        left = r - if i == 0 { 0 } else { self.strips[i - 1][1] };
                        right = x - r;
                        break r - rem;
                    }
                    if CACHE {
                        let [lo, hi, base, off, len] = self.cache[i];
                        if r >= lo && r < hi {
                            self.hits += 1;
                            self.payload
                                .extend_from_within(off as usize..(off + len) as usize);
                            left = r - lo;
                            right = hi - r;
                            break base + left;
                        }
                        self.trail.push((i, r));
                    }
                    width = width.min(h - r);
                    self.path.push(b.strips[i][2] as u8);
                    r = y + (r - x);
                    assert!(self.path.len() <= b.n as usize);
                };
                width = width.min(right);
                if CACHE {
                    let mut len = (self.payload.len() - p) as u32;
                    for &(i, r) in self.trail.iter().rev() {
                        let [x, h, _, _] = self.strips[i];
                        left = left.min(r - x);
                        right = right.min(h - r);
                        len += 1;
                        self.cache[i] = [r - left, r + right, dst - left, p as u32, len];
                    }
                }
                self.crossings += self.path.len();
                self.longest = self.longest.max(self.path.len());
                self.payload.extend(self.path.iter().rev());
                self.payload.push(a as u8);
                at += width;
                start += width;
                self.bands
                    .push([at, dst, p as u32, self.payload.len() as u32]);
            }
            start = next;
        }
        assert_eq!(at, b.m);
    }
    fn verify(&self, b: &Block) {
        let mut at = 0;
        let mut seen = vec![false; b.m as usize];
        for &[end, dst, p, q] in &self.bands {
            for i in 0..end - at {
                let d = (dst + i) as usize;
                assert!(!std::mem::replace(&mut seen[d], true));
                let e = b.edges[d];
                assert_eq!(e & ((1 << b.bits) - 1), b.q[(at + i) as usize]);
                assert_eq!(
                    &self.payload[p as usize..q as usize],
                    b.words[(e >> b.bits) as usize]
                );
            }
            at = end;
        }
        assert!(seen.iter().all(|&x| x));
    }
}
fn main() {
    let blocks = fixture::load();
    let mut o = Out::default();
    println!("round,id,shift,ns,cross,scans,bands,payload,longest,live,hits");
    for run in 0..8 {
        for (i, b) in blocks.iter().enumerate() {
            for shift in if run % 2 == 0 { [6, 106] } else { [106, 6] } {
                let t = std::time::Instant::now();
                if shift == 6 {
                    o.make::<6, false>(b)
                } else {
                    o.make::<6, true>(b)
                }
                let ns = t.elapsed().as_nanos();
                o.verify(b);
                println!(
                    "{run},{i},{shift},{ns},{},{},{},{},{},{},{}",
                    o.crossings,
                    o.scans,
                    o.bands.len(),
                    o.payload.len(),
                    o.longest,
                    16 * o.strips.len()
                        + 8 * o.images.len()
                        + 2 * o.index.len()
                        + 16 * o.bands.len()
                        + o.payload.len()
                        + o.longest
                        + if shift == 106 {
                            20 * b.strips.len() + 16 * o.longest
                        } else {
                            0
                        },
                    o.hits
                );
            }
        }
    }
}
