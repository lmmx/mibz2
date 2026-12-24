//! Four first-narrow jumps per query, constructed directly by reverse stopping.
use super::*;

const RING: usize = 32;
impl Cuts {
    // Bit j means the four consecutive rows beginning j positions to
    // the left of x belong to the same interval as x.
    fn mask4(&self, x: u32, n: u32) -> u32 {
        let j = (x >> 6) as usize;
        let k = x & 63;
        let mut left = (self.bits[j] << (63 - k)).leading_zeros();
        if k < 2 && j > 0 && left == 64 {
            left = k + 1 + self.bits[j - 1].leading_zeros();
        }
        let hi = 1u32 << (1 + left.min(3));
        let lo = 1 << 4u32.saturating_sub(self.right(x, n));
        hi.saturating_sub(lo)
    }
}

#[derive(Default, Clone, Copy)]
struct Step {
    row: u32,
    mask: u32,
} // high byte of row: label
#[derive(Default)]
struct Window {
    live: u32, // one nibble per prefix, short to long
    phase: usize,
    rows: [u32; RING],
    len: [usize; RING],
}
impl Window {
    fn push(&mut self, s: Step) {
        self.live = ((self.live << 4) | 15) & (s.mask * 0x11111111);
        self.phase = self.phase.wrapping_sub(1) & 31;
        self.len[self.phase] = ((32 - self.live.leading_zeros() as usize).div_ceil(4) + 1).min(8);
    }
    fn pull(&mut self, s: Step, valid: usize) -> u32 {
        self.push(s);
        let p = self.phase;
        let mut d = self.len[p];
        for _ in 1..4 {
            d += self.len[(p + d) & 31];
        }
        assert!((4..=valid).contains(&d));
        let to = self.rows[(p + d) & 31];
        let x = s.row & MASK;
        self.rows[p] = x;
        ((d as u32) << 24) | (to.wrapping_sub(x) & MASK)
    }
}

#[derive(Clone, Copy)]
struct Link {
    prev: u32,
    step: Step,
}
impl Link {
    fn blank() -> Self {
        Self {
            prev: END,
            step: Step::default(),
        }
    }
}
// A predecessor stream is already in the orientation needed to decide
// the reverse greedy horizon. The label and width mask refer to prev.
fn build(r: &Runs, n: u32) -> (Adaptive, usize) {
    let count = r.xs.len();
    let mut tails = vec![true; count];
    let mut links = Vec::with_capacity((count * 4).min(n as usize));
    links.resize(count, Link::blank());
    let mut cuts = r.f.clone();
    for (i, &start) in r.xs.iter().enumerate() {
        let mut x = start;
        let mut idx = i;
        let (mut live, mut t, mut remaining) = (15, 0, 4);
        loop {
            let (y, c) = r.back(x);
            let allowed = r.l.mask4(x, n);
            links[idx].step = Step {
                row: x | ((c as u32) << 24),
                mask: allowed,
            };
            if r.f.has(y) {
                let pred = r.f.id(y);
                tails[pred] = false;
                links[idx].prev = pred as u32;
                break;
            }
            live &= allowed;
            t += 1;
            if live == 0 || t == 8 {
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
                live = 15;
                t = 0;
            }
            cuts.set(y);
            links[idx].prev = links.len() as u32;
            idx = links.len();
            links.push(Link::blank());
            x = y;
        }
    }
    let k = cuts.index();
    assert_eq!(k, links.len());
    let mut a = Adaptive {
        cuts,
        records: vec![Entry::default(); k],
        tape: Vec::with_capacity(k + k / 2),
        seeds: 0,
        forward: 0,
        peak: 0,
    };
    for (i, &tail) in tails.iter().enumerate() {
        if tail {
            chain(&mut a, &mut links, i, r, n);
        }
    }
    let mut loops = 0;
    for i in 0..count {
        if links[i].prev != DONE {
            loops += 1;
            chain(&mut a, &mut links, i, r, n);
        }
    }
    a.tape.reverse();
    assert_eq!(a.tape.len(), k + a.forward - a.seeds);
    a.peak = 12 * links.capacity()
        + 8 * k
        + tails.capacity()
        + a.tape.capacity()
        + 12 * a.cuts.bits.len()
        + 12 * count
        + 24 * r.f.bits.len();
    (a, loops)
}

fn chain(a: &mut Adaptive, links: &mut [Link], mut i: usize, r: &Runs, n: u32) {
    let mut seed = [Step::default(); RING];
    let mut x = links[i].step.row & MASK;
    let mut size = 0;
    for _ in 0..4 {
        let mut live = 15;
        for _ in 0..8 {
            let (next, c) = r.step(x);
            let mask = r.f.mask4(x, n);
            seed[size] = Step {
                row: x | ((c as u32) << 24),
                mask,
            };
            x = next;
            size += 1;
            live &= mask;
            if live == 0 {
                break;
            }
        }
    }
    a.seeds += 1;
    a.forward += size;
    let mut w = Window::default();
    w.rows[0] = x;
    for &s in seed[1..size].iter().rev() {
        w.push(s);
        w.rows[w.phase] = s.row & MASK;
        a.tape.push((s.row >> 24) as u8);
    }
    let mut head = seed[0];
    let mut valid = size;
    loop {
        let j = a.cuts.id(head.row & MASK);
        let step = w.pull(head, valid);
        valid = (step >> 24) as usize + 1;
        a.tape.push((head.row >> 24) as u8);
        a.records[j] = Entry {
            step,
            end: a.tape.len() as u32,
        };
        let label = links[i].step;
        i = std::mem::replace(&mut links[i].prev, DONE) as usize;
        if i == END as usize || links[i].prev == DONE {
            break;
        }
        head = Step {
            row: links[i].step.row & MASK | label.row & !MASK,
            mask: label.mask,
        };
    }
}

pub fn bench() {
    println!("id\tn\tentries\tseeds\tloops\tforward\tqueries\ttape\tbuild_bytes\tbase_ns\tbuild_ns\tquery_ns\temit_ns\tsettle_ns");
    corpus::blocks(|b| {
        let k = mibz2::Kernels::detect();
        let t = Instant::now();
        let r = Runs::new(&b.rec, b.n);
        let base = t.elapsed().as_nanos();
        let t = Instant::now();
        let (a, loops) = build(&r, b.n as u32);
        let setup = t.elapsed().as_nanos();
        let t = Instant::now();
        let ids = a.sample(b.p, b.n);
        let probes = t.elapsed().as_nanos();
        let t = Instant::now();
        let pre = a.emit(&ids, b.n);
        let emit = t.elapsed().as_nanos();
        let t = Instant::now();
        let mut out = Vec::new();
        mibz2::rle::unrle(&pre, &mut out, k).unwrap();
        let crc = mibz2::crc::crc32(&out, k);
        let settle = t.elapsed().as_nanos();
        assert!(b.pre == pre && b.out == out && b.crc == crc);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id,
            b.n,
            a.records.len(),
            a.seeds,
            loops,
            a.forward,
            ids.len(),
            a.tape.len(),
            a.peak,
            base,
            setup,
            probes,
            emit,
            settle
        );
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    fn verify(l: &[u8]) {
        let n = l.len();
        let rec: Vec<_> = l.iter().map(|&x| (u16::from(x) << 8) | 1).collect();
        let r = Runs::new(&rec, n);
        let base = Adaptive::new::<8, 4>(&r, n as u32);
        let (a, _) = build(&r, n as u32);
        let mut psi: Vec<_> = (0..n).collect();
        psi.sort_by_key(|&i| l[i]);
        let mut last = None;
        for i in 0..n as u32 {
            let mut p = i;
            let mut key = [0; 4];
            let mut joined = vec![];
            for slot in &mut key {
                *slot = base.cuts.id(p);
                let e = base.records[*slot];
                p = go(p, e.step);
                joined.extend(base.word(e));
            }
            assert_eq!(a.cuts.has(i), last != Some(key));
            last = Some(key);
            let e = a.records[a.cuts.id(i)];
            assert_eq!(a.word(e), joined);
            assert_eq!(go(i, e.step), p);
            let expected: Vec<u8> = (0..n)
                .scan(i as usize, |x, _| {
                    *x = psi[*x];
                    Some(l[*x])
                })
                .collect();
            assert_eq!(a.emit(&a.sample(i, n), n), expected);
        }
    }
    #[test]
    fn powers() {
        for (alpha, nmax) in [(2usize, 10), (3, 7)] {
            for n in 1..=nmax {
                for mut code in 0..alpha.pow(n) {
                    let l: Vec<_> = (0..n)
                        .map(|_| {
                            let c = code % alpha;
                            code /= alpha;
                            c as u8
                        })
                        .collect();
                    verify(&l);
                }
            }
        }
        let mut state = 0x243f_6a88u32;
        for n in [31, 32, 33, 63, 64, 65, 127, 128, 129, 257, 513] {
            verify(&vec![17; n]);
            verify(&[vec![97; n], vec![55; n]].concat());
            verify(&(0..n).map(|i| u8::from(i == n - 1)).collect::<Vec<_>>());
            for width in [1, 8, 16, 32, 64] {
                let mut l = vec![];
                while l.len() < n {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    l.resize(
                        (l.len() + 1 + (state as usize) % width).min(n),
                        (state >> 28) as u8,
                    );
                }
                verify(&l);
            }
        }
    }
}
