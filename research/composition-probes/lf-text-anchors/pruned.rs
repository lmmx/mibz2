//! Width-limited extension from new cuts alone, without building intermediate trie nodes.
use super::*;

const END: u32 = u32::MAX;
const DONE: u32 = END - 1;

impl Cuts {
    // Distance strictly right, saturated at the end of the array or 64.
    fn right(&self, x: u32, n: u32) -> u32 {
        let j = (x >> 6) as usize;
        let k = x & 63;
        let mut d = ((self.bits[j] >> k) & !1).trailing_zeros();
        if d == 64 && k != 0 && j + 1 < self.bits.len() {
            d = d.min(64 - k + self.bits[j + 1].trailing_zeros());
        }
        d.min(n - x)
    }
    fn wide(&self, x: u32, n: u32, w: u32) -> bool {
        let j = (x >> 6) as usize;
        let k = x & 63;
        let mut l = (self.bits[j] << (63 - k)).leading_zeros();
        if l == 64 && k + 1 < w && j != 0 {
            l = l.min(k + 1 + self.bits[j - 1].leading_zeros());
        }
        l >= w || l + self.right(x, n) >= w
    }
}
#[derive(Clone, Copy)]
struct Node {
    row: u32, // top byte = symbol before this row
    prev: u32,
    rank: u32,
}
impl Node {
    fn new(x: u32) -> Self {
        Self {
            row: x,
            prev: END,
            rank: 0,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Entry {
    step: u32,
    end: u32,
} // high byte of step gives length
struct Adaptive {
    cuts: Cuts,
    records: Vec<Entry>,
    tape: Vec<u8>,
    seeds: usize,
    forward: usize,
    peak: usize,
}
impl Adaptive {
    fn new<const H: usize, const W: u32>(r: &Runs, n: u32) -> Self {
        assert!((1..=255).contains(&H) && (2..=64).contains(&W));
        let mut tails = vec![true; r.xs.len()];
        let mut a = Vec::with_capacity(2 * r.xs.len());
        a.extend(r.xs.iter().copied().map(Node::new));
        let mut cuts = r.f.clone();
        let mut heights = Vec::with_capacity(H + 1);
        let mut start = 0;
        for depth in 0..H {
            let stop = a.len();
            heights.push(stop);
            for i in start..stop {
                let (p, c) = r.back(a[i].row);
                a[i].row |= (c as u32) << 24;
                if r.f.has(p) {
                    let j = r.f.id(p);
                    tails[j] = false;
                    a[i].prev = j as u32;
                } else if depth + 1 < H && cuts.wide(p, n, W) {
                    a[i].prev = a.len() as u32;
                    a.push(Node::new(p));
                }
            }
            // Siblings of one depth must be tested on the same partition.
            for p in &a[stop..] {
                cuts.set(p.row);
            }
            start = stop;
            if stop == a.len() {
                break;
            }
        }
        let k = cuts.index();
        assert_eq!(a.len(), k);
        let mut records = vec![Entry::default(); k];
        let mut birth = vec![0u8; k + 1];
        let mut depth = 0;
        for (i, v) in a.iter_mut().enumerate() {
            if i == heights[depth] {
                depth += 1;
            }
            let x = v.row & MASK;
            let j = cuts.id(x);
            v.rank = j as u32;
            birth[j] = depth as u8;
        }
        for v in &a {
            let j = v.rank as usize;
            let t = if cuts.right(v.row & MASK, n) < W {
                birth[j].max(birth[j + 1]) as u32 + 1
            } else {
                H as u32
            };
            records[j].step = t << 24;
        }
        let mut this = Self {
            records,
            cuts,
            tape: Vec::with_capacity(k),
            seeds: 0,
            forward: 0,
            peak: 0,
        };
        for (i, &tail) in tails.iter().enumerate() {
            if tail {
                this.chain::<H>(r, &mut a, i);
            }
        }
        for i in 0..r.xs.len() {
            if a[i].prev != DONE {
                this.chain::<H>(r, &mut a, i);
            }
        }
        this.tape.reverse();
        assert_eq!(this.tape.len(), k + this.forward - this.seeds);
        this.peak = 12 * a.capacity()
            + 8 * k
            + birth.capacity()
            + tails.capacity()
            + this.tape.capacity()
            + 12 * this.cuts.bits.len()
            + 12 * r.xs.len()
            + 24 * r.f.bits.len()
            + 8 * heights.capacity();
        this
    }
    fn chain<const H: usize>(&mut self, r: &Runs, a: &mut [Node], mut i: usize) {
        self.seeds += 1;
        let t = (self.records[a[i].rank as usize].step >> 24) as usize;
        self.forward += t;
        let mut seed = [0u8; H];
        let mut history = [0u32; H];
        let mut p = a[i].row & MASK;
        for j in 0..t {
            (p, seed[j]) = r.step(p);
            history[j] = p;
        }
        self.tape.extend(seed[1..t].iter().rev());
        let mut c = seed[0];
        let mut phase = 0;
        let mut available = t;
        while i != END as usize && a[i].prev != DONE {
            let x = a[i].row & MASK;
            let e = &mut self.records[a[i].rank as usize];
            let len = (e.step >> 24) as usize;
            assert!(len <= available);
            let dest = history[(phase + len - 1) % H];
            e.step |= dest.wrapping_sub(x) & MASK;
            self.tape.push(c);
            e.end = self.tape.len() as u32;
            phase = (phase + H - 1) % H;
            history[phase] = x;
            available = len + 1;
            c = (a[i].row >> 24) as u8;
            i = std::mem::replace(&mut a[i].prev, DONE) as usize;
        }
    }
    fn word(&self, e: Entry) -> &[u8] {
        let s = self.tape.len() - e.end as usize;
        &self.tape[s..s + (e.step >> 24) as usize]
    }
    #[inline(never)]
    fn sample(&self, mut p: u32, n: usize) -> Vec<(u32, u32)> {
        let mut ids = Vec::with_capacity(self.records.len());
        let mut d = 0;
        while d < n {
            let id = self.cuts.id(p);
            let e = self.records[id];
            ids.push((d as u32, id as u32));
            p = go(p, e.step);
            d += (e.step >> 24) as usize;
        }
        ids
    }
    fn emit(&self, ids: &[(u32, u32)], n: usize) -> Vec<u8> {
        let mut out = vec![0; n];
        for &(d, j) in ids.iter().rev() {
            let word = self.word(self.records[j as usize]);
            let width = word.len().min(n - d as usize);
            out[d as usize..][..width].copy_from_slice(&word[..width]);
        }
        out
    }
}
fn measure<const H: usize, const W: u32>(b: &corpus::Block, r: &Runs, base: u128) {
    let k = mibz2::Kernels::detect();
    let now = Instant::now();
    let a = Adaptive::new::<H, W>(r, b.n as u32);
    let build = now.elapsed().as_nanos();
    let now = Instant::now();
    let ids = a.sample(b.p, b.n);
    let probes = now.elapsed().as_nanos();
    let now = Instant::now();
    let pre = a.emit(&ids, b.n);
    let emit = now.elapsed().as_nanos();
    let now = Instant::now();
    let mut out = Vec::new();
    mibz2::rle::unrle(&pre, &mut out, k).unwrap();
    let crc = mibz2::crc::crc32(&out, k);
    let settle = now.elapsed().as_nanos();
    assert!(b.pre == pre && out == b.out && b.crc == crc);
    println!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        b.id,
        b.n,
        b.m,
        H,
        W,
        a.records.len(),
        a.tape.len(),
        a.seeds,
        a.forward,
        ids.len(),
        a.peak,
        base,
        build,
        probes,
        emit,
        settle
    );
}
#[cfg(collapse)]
pub mod collapse;
#[cfg(schedule)]
pub mod schedule;
#[cfg(not(any(collapse, schedule)))]
pub fn bench() {
    println!("id\tn\tm\tcap\tw\tentries\ttape\tseeds\tforward\tqueries\tbuild_bytes\tbase_ns\tbuild_ns\tquery_ns\temit_ns\tsettle_ns");
    corpus::blocks(|b| {
        let t = Instant::now();
        let r = Runs::new(&b.rec, b.n);
        let base = t.elapsed().as_nanos();
        measure::<8, 4>(b, &r, base);
        measure::<32, 8>(b, &r, base);
        measure::<128, 16>(b, &r, base);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    // Independent width calculation. A neighbour must follow the same raw
    // run at every step. Translation preserves its distance from the mark.
    fn check<const H: usize, const W: u32>(l: &[u8], pi: &[usize], r: &Runs) {
        let n = l.len();
        let a = Adaptive::new::<H, W>(r, n as u32);
        for p in 0..n {
            let id = a.cuts.id(p as u32);
            let e = a.records[id];
            let mut text = Vec::new();
            let (mut left, mut right) = (n, n);
            let mut x = p;
            for _ in 0..H {
                let j = r.xs.partition_point(|&v| v as usize <= x) - 1;
                left = left.min(x - r.xs[j] as usize);
                right = right.min(r.xs.get(j + 1).copied().unwrap_or(n as u32) as usize - x);
                x = pi[x];
                text.push(l[x]);
                if left + right < W as usize {
                    break;
                }
            }
            assert_eq!(
                text.len(),
                (e.step >> 24) as usize,
                "p={p} l={l:?} H={H} W={W}"
            );
            assert_eq!(go(p as u32, e.step) as usize, x);
            assert_eq!(a.word(e), text);
            while text.len() < n {
                x = pi[x];
                text.push(l[x]);
            }
            let ids = a.sample(p as u32, n);
            assert_eq!(a.emit(&ids, n), text[..n]);
        }
    }
    fn case(l: &[u8]) {
        let rec: Vec<_> = l.iter().map(|&c| (c as u16) << 8 | 1).collect();
        let r = Runs::new(&rec, l.len());
        let mut pi: Vec<_> = (0..l.len()).collect();
        pi.sort_by_key(|&i| l[i]);
        check::<1, 2>(l, &pi, &r);
        check::<3, 2>(l, &pi, &r);
        check::<8, 4>(l, &pi, &r);
        check::<32, 8>(l, &pi, &r);
        check::<128, 16>(l, &pi, &r);
        check::<128, 2>(l, &pi, &r);
        check::<128, 64>(l, &pi, &r);
    }
    #[test]
    fn all_marks() {
        for (alphabet, max) in [(2usize, 10usize), (3, 7)] {
            for n in 1..=max {
                for mut code in 0..alphabet.pow(n as u32) {
                    let l: Vec<_> = (0..n)
                        .map(|_| {
                            let c = code % alphabet;
                            code /= alphabet;
                            c as u8
                        })
                        .collect();
                    case(&l);
                }
            }
        }
    }
    #[test]
    fn boundaries() {
        for n in [63, 64, 65, 127, 128, 129, 257] {
            case(&vec![7; n]);
            case(&[vec![98; n], vec![97; n]].concat());
            case(
                &(0..n)
                    .map(|i| ((i * 31 + 9 * i * i) % 113) as u8)
                    .collect::<Vec<_>>(),
            );
            case(
                &(0..n)
                    .map(|i| ((i / 9 + i / 35) % 3) as u8)
                    .collect::<Vec<_>>(),
            );
            case(&(0..n).map(|i| u8::from(i == n / 2)).collect::<Vec<_>>());
        }
    }
}
