//! Standalone small-column oracle, every mark, including disconnected inputs.
#![forbid(unsafe_code)]
mod cells;
mod verify;
use cells::{trace, Chart, Input, Product};
#[derive(Default)]
struct Suite {
    chart: Chart,
    out: Product,
    cases: usize,
    missed: usize,
    failures: usize,
    max_cuts: usize,
    longest: usize,
}

impl Suite {
    fn check(&mut self, last: &[u8], mark: usize, limit: usize) {
        let n = last.len();
        let mut first = [0u32; 256];
        let mut psi = (0..n).collect::<Vec<_>>();
        psi.sort_by_key(|&i| last[i]);
        let mut lf = vec![0; n];
        for (i, &j) in psi.iter().enumerate() {
            lf[j] = i;
        }
        for &a in last {
            first[a as usize] += 1;
        }
        let mut sum = 0;
        for x in &mut first {
            let width = *x;
            *x = sum;
            sum += width;
        }
        let mut kept = vec![true; n];
        let mut header = Vec::new();
        let mut i = 0;
        while i < n {
            let a = last[i];
            let mut stop = i + 1;
            while stop < n && last[stop] == a {
                stop += 1;
            }
            if stop - i > limit {
                let mut from = i;
                while from < stop {
                    if from == mark {
                        from += 1;
                        continue;
                    }
                    let to = if (from..stop).contains(&mark) {
                        mark
                    } else {
                        stop
                    };
                    kept[from..to].fill(false);
                    header.extend([
                        from as u32,
                        lf[from] as u32,
                        ((to - from) as u32) * 256 + a as u32,
                    ]);
                    from = to;
                }
            }
            i = stop;
        }
        let strips = header.len() / 3;
        let mut images = (0..strips as u32).collect::<Vec<_>>();
        images.sort_unstable_by_key(|&i| header[3 * i as usize + 1]);
        header.extend(images);
        let g = Input {
            n: n as u32,
            strips,
            header: &header,
            first: &first,
        };
        trace::<true>(g, &mut self.chart, &mut self.out).unwrap();
        let c = verify::dense(g, &self.out, &self.chart);
        if limit >= cells::WIDTH as usize {
            assert!(c.promoted <= 2);
        }
        assert!((1..=2 * strips + 1).contains(&c.actions));
        assert!(self.out.bytes_used() <= n);
        assert!(self.chart.allocated() >= 8 * n.div_ceil(16));
        assert!(self.out.allocated() >= n);
        self.cases += 1;
        self.missed += usize::from(c.area + (self.out.reached as usize) < n);
        self.longest = self.longest.max(c.longest);
        self.max_cuts = self.max_cuts.max(c.cuts);
        // Recover the real marked component in the forward direction.
        let mut rank = vec![usize::MAX; n];
        let mut m = 0;
        for i in 0..n {
            if kept[i] {
                rank[i] = m;
                m += 1;
            }
        }
        let mut table = vec![(usize::MAX, usize::MAX); m];
        let mut base = 0;
        let mut band = 0;
        let mut k = 0;
        for &row in &psi {
            if !kept[row] {
                continue;
            }
            let d = self.out.paths[band];
            let dst = d.dst as usize + k - base;
            assert_eq!(table[dst].0, usize::MAX);
            table[dst] = (rank[row], band);
            k += 1;
            if k == d.end as usize {
                base = k;
                band += 1;
            }
        }
        let mut x = mark;
        let mut y = rank[mark];
        let mut i = 0;
        while i < n {
            let (z, b) = table[y];
            for &a in self.out.word(b) {
                if i == n {
                    break;
                }
                x = psi[x];
                self.failures += usize::from(a != last[x]);
                assert_eq!(a, last[x]);
                i += 1;
            }
            y = z;
        }
    }
}

fn main() {
    let mut s = Suite::default();
    let shape = Input {
        n: 900000,
        strips: cells::MAX_STRIPS + 1,
        header: &[],
        first: &[0; 256],
    };
    assert!(s.chart.compile(shape).is_none());
    for (a, hi) in [(2usize, 9u32), (3, 7)] {
        let start = s.cases;
        for n in 1..=hi {
            for mut v in 0..a.pow(n) {
                let col = (0..n)
                    .map(|_| {
                        let d = v % a;
                        v /= a;
                        d as u8
                    })
                    .collect::<Vec<_>>();
                for p in 0..col.len() {
                    for k in [1, 2, 3, 16] {
                        s.check(&col, p, k);
                    }
                }
            }
        }
        println!("alphabet {a} to {hi}, cases {}", s.cases - start);
    }
    // One 16-row cell crosses an ordinary strip, its marked singleton,
    // a tiny right fragment, a thin gap and another thick strip.
    let mut hard = vec![5; 22];
    hard.extend([3, 1]);
    hard.extend([1; 32]);
    s.check(&hard, 18, 16);
    let ids = (16..32)
        .map(|x| s.chart.step::<false>(x, &mut 0).symbol())
        .collect::<Vec<_>>();
    assert_eq!(ids, [5, 5, 256, 5, 5, 5, 256, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
    println!("counterexample L=5^22 3 1^33, mark=18, [16,32) labels {ids:?}");
    let mut records = Vec::new();
    for n in [16, 17, 126, 127, 128, 254, 256, 257] {
        records.resize(records.len() + n, records.len() as u8);
    }
    for (x, k) in [(&hard, 16), (&records, 16)] {
        for p in 0..x.len() {
            s.check(x, p, k);
        }
    }
    s.check(&[1; 257], 128, 16);
    let mut tall = vec![0; 899_999];
    tall.push(1);
    // This orientation closes the thick-only 0 loops.
    s.check(&tall, 0, 16);
    tall.rotate_right(1);
    // A single one preceding the zeros gives a near-full excursion.
    s.check(&tall, 0, 16);
    assert!(s.longest >= 899_998);
    println!(
        "all {} short-area {} max_height {} max_boundary_cuts {} failures {}",
        s.cases, s.missed, s.longest, s.max_cuts, s.failures
    );
    // Exact chunk boundaries, simultaneous retirements and long drains.
    let before = s.cases;
    for n in [
        1, 15, 16, 17, 47, 48, 49, 63, 64, 65, 79, 80, 81, 127, 128, 129, 255, 256,
    ] {
        let mut v: Vec<u8> = (0..n).map(|i| i as u8).collect();
        s.check(&v, 0, 16);
        v.reverse();
        s.check(&v, n - 1, 16);
    }
    let mut x = 5u32;
    let mut v = Vec::new();
    for _ in 0..3500 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        let count = [1, 2, 16, 17, 18, 47, 64, 211][x as usize % 8];
        v.resize(v.len() + count, (x >> 16) as u8);
    }
    for cut in [1, 3, 16] {
        for mark in [0, 1, 127, 128, 2077, 40781, v.len() / 2, v.len() - 1] {
            s.check(&v, mark, cut);
        }
    }
    println!(
        "cross-chunk additional {} failures {}",
        s.cases - before,
        s.failures
    );
}
