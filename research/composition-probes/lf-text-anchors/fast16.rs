//! Fixed-16 clock. A base inverse probe supplies both the predecessor
//! and its index when that predecessor is a cut. No per-row jump table.
#![forbid(unsafe_code)]
mod corpus;
use std::time::Instant;
const MASK: u32 = 0x00ff_ffff;
const END: u32 = u32::MAX;
const DONE: u32 = END - 1;
const T: usize = 16;
const LANES: usize = 8;
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Cell {
    bits: u32,
    before: u32,
}
#[derive(Clone)]
struct Index(Vec<Cell>);
impl Index {
    fn new(n: usize) -> Self {
        Self(vec![Cell::default(); n.div_ceil(32)])
    }
    fn set(&mut self, x: u32) {
        self.0[(x >> 5) as usize].bits |= 1 << (x & 31);
    }
    fn build(&mut self) -> usize {
        let mut c = 0;
        for v in &mut self.0 {
            v.before = c;
            c += v.bits.count_ones();
        }
        c as usize
    }
    #[inline(always)]
    fn locate(&self, x: u32) -> (usize, bool) {
        let v = self.0[(x >> 5) as usize];
        let t = v.bits << (31 - (x & 31));
        ((v.before + t.count_ones() - 1) as usize, t >> 31 != 0)
    }
}
#[derive(Clone, Copy, Default)]
struct Edge {
    step: u32,
    tag: u32,
}
struct Base {
    f: Index,
    l: Index,
    psi: Vec<Edge>,
    lf: Vec<Edge>,
}
#[inline(always)]
fn go(x: u32, p: u32) -> u32 {
    x.wrapping_add(p) & MASK
}
impl Base {
    #[inline(never)]
    fn make(rec: &[u16], n: usize) -> Self {
        let mut x = [0u32; 256];
        let mut ids = [0usize; 256];
        let mut last = 256;
        for &w in rec {
            let c = (w >> 8) as usize;
            x[c] += u32::from(w & 255);
            ids[c] += usize::from(c != last);
            last = c;
        }
        let (mut off, mut count) = (0, 0);
        for i in 0..256 {
            let a = x[i];
            let b = ids[i];
            x[i] = off;
            ids[i] = count;
            off += a;
            count += b;
        }
        assert_eq!(off as usize, n);
        let (mut f, mut l) = (Index::new(n), Index::new(n));
        let mut psi = vec![Edge::default(); count];
        let mut lf = Vec::with_capacity(count);
        let mut y = 0u32;
        last = 256;
        for &w in rec {
            let c = (w >> 8) as usize;
            if c != last {
                let j = ids[c];
                ids[c] += 1;
                let src = x[c];
                let byte = (c as u32) << 24;
                f.set(src);
                l.set(y);
                psi[j] = Edge {
                    step: y.wrapping_sub(src) & MASK | byte,
                    tag: src,
                };
                lf.push(Edge {
                    step: src.wrapping_sub(y) & MASK | byte,
                    tag: j as u32,
                });
                last = c;
            }
            let len = u32::from(w & 255);
            x[c] += len;
            y += len;
        }
        assert_eq!(f.build(), count);
        assert_eq!(l.build(), count);
        Self { f, l, psi, lf }
    }
}
#[derive(Clone, Copy, Default)]
struct Node {
    at: u32,
    prev: u32,
}
#[derive(Clone, Copy, Default)]
struct Token {
    step: u32,
    end: u32,
}
struct Table {
    index: Index,
    tokens: Vec<Token>,
    tape: Vec<u8>,
    seeds: usize,
    peak: usize,
}
impl Table {
    #[inline(never)]
    fn new(b: &Base, n: usize) -> Self {
        let r = b.psi.len();
        let mut index = b.f.clone();
        let mut tails = vec![true; r];
        let mut a = Vec::with_capacity((3 * r).min(n));
        a.resize(r, Node::default());
        for (j, edge) in b.psi.iter().enumerate() {
            let mut x = edge.tag;
            let mut id = j;
            for depth in 1..=T {
                let (i, head) = b.l.locate(x);
                let v = b.lf[i];
                let p = go(x, v.step);
                let at = x | (v.step & !MASK);
                if head {
                    // D=LF(H): no second rank lookup, or even second mask test.
                    tails[v.tag as usize] = false;
                    a[id] = Node { at, prev: v.tag };
                    break;
                }
                if depth == T {
                    a[id] = Node { at, prev: END };
                    break;
                }
                let prev = a.len() as u32;
                a[id] = Node { at, prev };
                id = prev as usize;
                index.set(p);
                a.push(Node::default());
                x = p;
            }
        }
        let k = index.build();
        assert_eq!(k, a.len());
        let starts: Vec<_> = tails
            .iter()
            .enumerate()
            .filter_map(|(i, &v)| v.then_some(i as u32))
            .collect();
        let mut t = Self {
            index,
            tokens: vec![Token::default(); k],
            tape: Vec::with_capacity(k + (T - 1) * starts.len()),
            seeds: 0,
            peak: 0,
        };
        for batch in starts.chunks(LANES) {
            t.batch(b, &mut a, batch);
        }
        // A closed component with no large gap has no tail.
        for i in 0..r {
            if a[i].prev != DONE {
                t.batch(b, &mut a, &[i as u32]);
            }
        }
        assert_eq!(t.tape.len(), k + (T - 1) * t.seeds);
        t.tape.reverse();
        t.peak = 8 * a.capacity()
            + tails.capacity()
            + 4 * starts.capacity()
            + 8 * t.tokens.capacity()
            + t.tape.capacity()
            + 8 * (t.index.0.capacity()
                + b.f.0.capacity()
                + b.l.0.capacity()
                + b.lf.capacity()
                + b.psi.capacity());
        t
    }
    #[inline(never)]
    fn batch(&mut self, b: &Base, a: &mut [Node], starts: &[u32]) {
        let mut dest = [0u32; LANES];
        let mut path = [[0u32; T]; LANES];
        let mut letters = [[0u8; T]; LANES];
        for (lane, &j) in starts.iter().enumerate() {
            dest[lane] = b.psi[j as usize].tag;
        }
        // Only active lanes incur probes.
        for d in 0..T {
            for lane in 0..starts.len() {
                let x = dest[lane];
                let p = b.psi[b.f.locate(x).0].step;
                path[lane][d] = x;
                letters[lane][d] = (p >> 24) as u8;
                dest[lane] = go(x, p);
            }
        }
        self.seeds += starts.len();
        for (lane, &start) in starts.iter().enumerate() {
            let mut to = dest[lane];
            let mut curr = start;
            let mut byte = letters[lane][0];
            let mut phase = 0usize;
            self.tape.extend(letters[lane][1..].iter().rev());
            while curr != END {
                let node = &mut a[curr as usize];
                if node.prev == DONE {
                    break;
                }
                let x = node.at & MASK;
                self.tape.push(byte);
                self.tokens[self.index.locate(x).0] = Token {
                    step: to.wrapping_sub(x),
                    end: self.tape.len() as u32,
                };
                path[lane][phase] = x;
                phase = phase.wrapping_sub(1) & 15;
                to = path[lane][phase];
                byte = (node.at >> 24) as u8;
                curr = std::mem::replace(&mut node.prev, DONE);
            }
        }
    }
    #[inline(never)]
    fn sample(&self, mut x: u32, n: usize) -> Vec<u32> {
        let mut v = Vec::with_capacity(n.div_ceil(T));
        for _ in 0..n.div_ceil(T) {
            let z = self.tokens[self.index.locate(x).0];
            v.push(z.end);
            x = x.wrapping_add(z.step);
        }
        v
    }
    #[inline(never)]
    fn write(&self, destinations: &[u32], n: usize) -> Vec<u8> {
        let mut v = vec![0; n];
        for (&j, dst) in destinations.iter().zip(v.chunks_mut(T)).rev() {
            let x = self.tape.len() - j as usize;
            dst.copy_from_slice(&self.tape[x..x + dst.len()]);
        }
        v
    }
}
fn main() {
    println!("id\tn\tr\tentries\tseeds\tforward\tqueries\ttape\tbuild_bytes\tbase_ns\tbuild_ns\tquery_ns\temit_ns\tsettle_ns");
    corpus::blocks(|b| {
        let k = mibz2::Kernels::detect();
        let t = Instant::now();
        let base = Base::make(&b.rec, b.n);
        let init = t.elapsed().as_nanos();
        let t = Instant::now();
        let a = Table::new(&base, b.n);
        let build = t.elapsed().as_nanos();
        let t = Instant::now();
        let ids = a.sample(b.p, b.n);
        let query = t.elapsed().as_nanos();
        let t = Instant::now();
        let pre = a.write(&ids, b.n);
        let emit = t.elapsed().as_nanos();
        let t = Instant::now();
        let mut out = Vec::new();
        mibz2::rle::unrle(&pre, &mut out, k).unwrap();
        let crc = mibz2::crc::crc32(&out, k);
        let settle = t.elapsed().as_nanos();
        assert!(pre == b.pre && out == b.out && crc == b.crc);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id,
            b.n,
            base.psi.len(),
            a.tokens.len(),
            a.seeds,
            T * a.seeds,
            ids.len(),
            a.tape.len(),
            a.peak,
            init,
            build,
            query,
            emit,
            settle
        );
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(l: &[u8]) {
        let n = l.len();
        let r: Vec<_> = l.iter().map(|&x| u16::from(x) << 8 | 1).collect();
        let b = Base::make(&r, n);
        let a = Table::new(&b, n);
        let mut psi: Vec<_> = (0..n).collect();
        psi.sort_by_key(|&i| l[i]);
        for i in 0..n {
            let mut y = i;
            let mut expected = Vec::new();
            let mut split = false;
            for j in 0..n.max(T) {
                if j < T {
                    split |= b.f.locate(y as u32).1;
                }
                y = psi[y];
                expected.push(l[y]);
                if j + 1 == T {
                    let (key, is_new) = a.index.locate(i as u32);
                    let e = a.tokens[key];
                    assert_eq!(is_new, split);
                    assert_eq!((i as u32).wrapping_add(e.step) as usize, y);
                    let at = a.tape.len() - e.end as usize;
                    assert_eq!(&a.tape[at..at + T], expected);
                }
            }
            assert_eq!(a.write(&a.sample(i as u32, n), n), expected[..n]);
        }
    }
    #[test]
    fn every_row() {
        for (num, limit) in [(2usize, 10), (3, 7)] {
            for n in 1..=limit {
                for mut code in 0..num.pow(n) {
                    let l: Vec<_> = (0..n)
                        .map(|_| {
                            let x = code % num;
                            code /= num;
                            x as u8
                        })
                        .collect();
                    check(&l);
                }
            }
        }
        for n in [31, 32, 33, 63, 64, 65, 129, 257, 511] {
            check(&vec![99; n]);
            check(&[vec![98; n], vec![97; n]].concat());
            check(&(0..n).map(|i| u8::from(i == n - 1)).collect::<Vec<_>>());
            check(
                &(0..n)
                    .map(|i| ((i * i / 41 + i / 37) % 17) as u8)
                    .collect::<Vec<_>>(),
            );
        }
    }
}
