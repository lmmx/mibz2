// Construction in order of the intermediate rank y. Its incoming band is
// selected by the byte that survives Pass 1. Its outgoing label and rank,
// if useful, arrive via a monotone stream of literal fragments.
#[derive(Clone, Copy, Default)]
struct Incoming {
    at: u32,
    end: u32,
    code: u32,
    next: usize,
}
impl Incoming {
    fn take(&mut self, bands: &[super::Band], n: u32) -> (usize, u32, u32) {
        if self.at == self.end {
            let k = self.next;
            let b = bands[k];
            self.at = b.dst();
            self.end = self.at + b.end() - if k == 0 { 0 } else { bands[k - 1].end() };
            self.code = b.code();
            self.next += 1;
        }
        let span = (self.end - self.at).min(n);
        let x = self.at;
        self.at += span;
        (x as usize, self.code, span)
    }
}
struct Run<'a> {
    records: &'a [u16],
    orig: u32,
    limit: u32,
    i: usize,
    raw: u32,
    byte: u8,
    left: u32,
}
impl Run<'_> {
    fn next(&mut self) {
        loop {
            let word = self.records[self.i];
            self.i += 1;
            self.byte = (word >> 8) as u8;
            let mut width = (word & 255) as u32;
            while self.i < self.records.len() && self.records[self.i] >> 8 == word >> 8 {
                width += (self.records[self.i] & 255) as u32;
                self.i += 1;
            }
            let keep = self.orig.wrapping_sub(self.raw) < width;
            self.raw += width;
            if width <= self.limit {
                self.left = width;
                return;
            }
            if keep {
                self.left = 1;
                return;
            }
        }
    }
}
struct Pass<'a> {
    y: usize,
    marks: [usize; 97],
    id: usize,
    edges: &'a mut [u32],
    bits: u32,
    base: u32,
    incoming: [Incoming; 256],
    bands: &'a [super::Band],
    run: Run<'a>,
    dense: &'a [u8],
    joins: usize,
    pieces: usize,
    reads: usize,
    spent: usize,
    fragments: usize,
}
impl Pass<'_> {
    #[inline(always)]
    fn emit<const JOIN: bool, const DENSE: bool>(
        &mut self,
        end: usize,
        src: &[u8],
        hi: u32,
        b: u32,
    ) {
        let begin = self.y;
        while self.y < end {
            let y = self.y;
            let (letter, len) = if DENSE {
                (self.dense[y], 1)
            } else {
                if self.run.left == 0 {
                    self.run.next();
                    if cfg!(audit) {
                        self.reads += 1
                    }
                }
                (self.run.byte, self.run.left.min((end - y) as u32))
            };
            let (x, a, w) = self.incoming[letter as usize].take(self.bands, len);
            let width = w as usize;
            let d = &mut self.edges[x..x + width];
            if JOIN && fits(a) {
                let tag = ((self.base + (a - S) * WIDTH + b - S) << self.bits) | hi;
                if DENSE {
                    let at = 2 * (y - begin);
                    d[0] = tag | u16::from_le_bytes([src[at], src[at + 1]]) as u32;
                } else {
                    outq::fill_fwd_overlap(d, &src[2 * (y - begin)..2 * (y - begin + width)], tag);
                }
                if cfg!(audit) {
                    self.joins += width
                }
            } else {
                let tag = a << self.bits;
                for (j, e) in d.iter_mut().enumerate() {
                    *e = tag | (y + j) as u32
                }
            }
            if !DENSE {
                self.run.left -= w;
            }
            self.y += width;
            if cfg!(audit) {
                self.pieces += 1
            }
        }
    }
    fn supply<const DENSE: bool>(&mut self, lo: usize, hi: u32, b: u32, src: &[u8]) {
        assert!(lo >= self.y);
        let end = lo + src.len() / 2;
        self.emit::<false, DENSE>(lo, &[], 0, 0);
        if cfg!(audit) {
            self.spent += end - lo;
            self.fragments += 1;
        }
        // The ranks between contiguous eligible bands need no second link.
        while self.marks[self.id] < lo {
            self.id += 1;
        }
        while self.marks[self.id] < end {
            let mark = self.marks[self.id];
            self.id += 1;
            self.emit::<true, DENSE>(mark, &src[2 * (self.y - lo)..], hi, b);
            self.emit::<false, DENSE>(mark + 1, &[], 0, 0);
        }
        self.emit::<true, DENSE>(end, &src[2 * (self.y - lo)..], hi, b);
    }
}
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn wire<const C: usize, const STRIDE: usize>(
    o: &mut Kernel,
    m: usize,
    mark: u32,
    out: &[u8],
    heads: &outq::Heads,
    cursors: &[usize; 256],
    bits: u32,
    records: &[u16],
    p: u32,
    limit: u32,
) -> bool {
    let mode = MODE.load(Relaxed);
    if mode == 0 || records.is_empty() {
        return false;
    }
    let start = tick();
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    let base = o.lens.len() as u32;
    if m < 96 || base + SLOTS as u32 > stop {
        return false;
    }
    let mut c = Counts {
        blocks: 1,
        retained: m,
        bands: o.bands.len(),
        ..Counts::default()
    };
    let mut marks = [m; 97];
    let first = ((m - mark as usize) * 96).div_ceil(m);
    for (i, v) in marks[..96].iter_mut().enumerate() {
        *v = (mark as usize + ((first + i) % 96) * m / 96) % m;
    }
    if cfg!(audit) {
        assert!(marks.windows(2).all(|w| w[0] < w[1]))
    }
    let mut dense = Vec::new();
    if mode == 3 {
        dense.resize(m + 16, 0);
        let mut j = 0;
        super::each_run(records, p, limit, |a, _, w, keep| {
            if keep {
                if w <= 16 {
                    dense[j..j + 16].fill(a)
                } else {
                    dense[j..j + w as usize].fill(a)
                }
                j += w as usize;
            }
        });
        assert_eq!(j, m);
    }
    let setup = tick();
    let mut pass = Pass {
        y: 0,
        marks,
        id: 0,
        edges: &mut o.edges[..m],
        bits,
        base,
        incoming: std::array::from_fn(|i| Incoming {
            next: cursors[i],
            ..Incoming::default()
        }),
        bands: &o.bands,
        run: Run {
            records,
            orig: p,
            limit,
            i: 0,
            raw: 0,
            byte: 0,
            left: 0,
        },
        dense: &dense,
        joins: 0,
        pieces: 0,
        reads: 0,
        spent: 0,
        fragments: 0,
    };
    if mode != 1 {
        let mut k = 0;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(o.bands.len());
            let bands = &o.bands[cursors[a]..end];
            if bands.is_empty() {
                continue;
            }
            if !fits(a as u32) {
                k = bands.last().unwrap().end();
                continue;
            }
            let mut q = outq::ReaderOf::<C, STRIDE>::new(out, &o.spill, heads, a);
            for &b in bands {
                let span = (b.end() - k) as usize;
                k = b.end();
                if b.code() >= 256 {
                    q.fragments(span, |_, _| {});
                    continue;
                }
                let mut lo = b.dst() as usize;
                if cfg!(audit) {
                    assert_eq!(b.code(), a as u32)
                }
                q.fragments(span, |src, hi| {
                    if mode == 3 {
                        pass.supply::<true>(lo, hi, a as u32, src)
                    } else {
                        pass.supply::<false>(lo, hi, a as u32, src)
                    }
                    lo += src.len() / 2;
                });
            }
        }
    }
    if mode == 3 {
        pass.emit::<false, true>(m, &[], 0, 0)
    } else {
        pass.emit::<false, false>(m, &[], 0, 0)
    }
    let filled = tick();
    if cfg!(audit) {
        c.offered = pass.joins;
        c.compare = pass.pieces;
        c.targets = pass.reads;
        c.lits = pass.spent;
        c.frags = pass.fragments;
        c.fragbytes = dense.len();
        let mut stock = vec![0; m];
        super::wire_fwd_edges::<C, STRIDE>(
            out,
            &o.spill,
            heads,
            &o.bands,
            cursors,
            bits,
            false,
            &mut stock,
            &mut [],
        );
        let mut anchors = vec![false; m];
        for &x in &marks[..96] {
            anchors[x] = true
        }
        let mut joined = 0;
        for (&x, &e) in stock.iter().zip(o.edges[..m].iter()) {
            let y = (x & ((1 << bits) - 1)) as usize;
            let z = stock[y];
            if mode == 1 || !fits(x >> bits) || !fits(z >> bits) || anchors[y] {
                assert_eq!(x, e);
                continue;
            }
            joined += 1;
            assert_eq!(e, ((base + ((x >> bits) - S) * WIDTH - S) << bits) + z);
            c.overlap += (o.edges[y] >> bits >= base) as usize;
        }
        assert_eq!(joined, c.offered);
    }
    drop(dense);
    if mode != 1 {
        extend(o);
    }
    let end = tick();
    c.frags_ns = delta(start, setup);
    c.fill_ns = delta(setup, filled);
    c.extend_ns = delta(filled, end);
    c.wire_ns = delta(start, end);
    c.add();
    true
}
