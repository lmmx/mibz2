// Audit inverse incidence and permanent names. The timed implementation
// has to create the physical inverse without building a forward return.
#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
use mibz2::{Kernels, Supply};
include!("fold.rs");
struct Truth {
    u: Vec<usize>,   // retained rank -> L position
    end: Vec<usize>, // start and terminal of each retained run
    lf: Vec<usize>,
    back: Vec<usize>, // rank of previous retained row
    code: Vec<u32>,   // forward word on its arc to current rank
    sorted: Vec<usize>,
    root: usize,
}
impl Truth {
    fn new(s: &Supply, l: &[u8], p: usize, h: usize) -> Self {
        let t = s.view();
        let n = l.len();
        let m = t.edges.len();
        let mut index = vec![n; n];
        let mut u = vec![];
        let mut end = vec![0];
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && l[j] == l[i] {
                j += 1;
            }
            for x in i..j {
                if j - i <= h || x == p {
                    index[x] = u.len();
                    u.push(x);
                }
            }
            if *end.last().unwrap() < u.len() {
                end.push(u.len());
            }
            i = j;
        }
        assert_eq!((u.len(), index[p]), (m, t.mark as usize));
        let mut freq = [0usize; 256];
        for &a in l {
            freq[a as usize] += 1;
        }
        let mut y = 0;
        for f in &mut freq {
            let z = *f;
            *f = y;
            y += z;
        }
        let lf: Vec<_> = l
            .iter()
            .map(|&a| {
                let x = &mut freq[a as usize];
                *x += 1;
                *x - 1
            })
            .collect();
        let mut sorted: Vec<_> = (0..m).collect();
        sorted.sort_by_key(|&z| l[u[z]]);
        let mut back = vec![n; m];
        let mut code = vec![u32::MAX; m];
        s.ribbons(|v, d, w, c| {
            assert!(w > 0);
            let a = l[u[sorted[v]]];
            for i in 0..w {
                let z = sorted[v + i];
                assert_eq!(l[u[z]], a);
                let mut q = u[z];
                let word = t.word(c as usize);
                assert!(!word.is_empty());
                for (j, &b) in word.iter().rev().enumerate() {
                    assert_eq!(b, l[q]);
                    q = lf[q];
                    assert_eq!(index[q] < m, j + 1 == word.len());
                }
                let pred = index[q];
                assert_eq!(pred, d + i);
                assert_eq!(back[z], n);
                back[z] = pred;
                code[z] = c;
                if t.before.is_none() {
                    let e = t.edges[pred];
                    assert_eq!((e & ((1 << t.bits) - 1)) as usize, z);
                    assert_eq!(
                        if t.extra.is_empty() {
                            e >> t.bits
                        } else {
                            t.extra[pred]
                        },
                        c
                    );
                }
            }
        });
        assert!(back.iter().all(|&z| z < m));
        Self {
            u,
            end,
            lf,
            back,
            code,
            sorted,
            root: index[p],
        }
    }
    fn physical(&self, s: &Supply, l: &[u8], k: usize) -> (Stats, Vec<u8>) {
        let t = s.view();
        let m = self.u.len();
        let mut names = vec![u32::MAX; m + 16];
        let mut slab = [0; 256];
        let mut remain = [0; 256];
        let mut space = 0;
        let mut tails = 0;
        let mut letters = 0;
        let mut counts = [0usize; 256];
        for a in self.end.windows(2) {
            let c = l[self.u[a[0]]] as usize;
            let w = a[1] - a[0];
            assert!((1..=16).contains(&w));
            if counts[c] == 0 {
                letters += 1;
            }
            if k > 0 && remain[c] < w {
                tails += remain[c];
                slab[c] = space;
                remain[c] = k;
                space += k;
            }
            let (x, step) = if k > 0 {
                let x = slab[c];
                slab[c] += w;
                remain[c] -= w;
                (x, 1)
            } else {
                ((counts[c] << 8) | c, 256)
            };
            for j in 0..16 {
                names[a[0] + j] = (x + step * j) as u32;
            }
            counts[c] += w;
        }
        if k == 0 {
            let mut y = 0usize;
            let starts = counts.map(|q| {
                let x = y;
                y += q;
                x
            });
            for a in &mut names[..m] {
                *a = (*a >> 8) + starts[(*a & 255) as usize] as u32;
            }
            space = m;
        }
        assert_eq!(space, m + remain.iter().sum::<usize>() + tails);
        let bits = (usize::BITS - (space + 96 - 1).leading_zeros()).max(1);
        let old = t.bits;
        let mut used = vec![false; space];
        // A wide pair here allows the audit to count widths that a packed tour cannot run.
        let mut e = vec![(u32::MAX, u32::MAX); space];
        let mut bands = 0;
        let mut fragments = 0;
        let mut large = 0;
        let mut long = 0;
        s.ribbons(|v, d, w, c| {
            bands += 1;
            let mut j = 0;
            while j < w {
                let off = names[self.sorted[v + j]] as usize;
                let start = j;
                loop {
                    let z = self.sorted[v + j];
                    let at = names[z] as usize;
                    assert_eq!(at, off + j - start);
                    assert!(!used[at]);
                    used[at] = true;
                    e[at] = (names[d + j], c);
                    j += 1;
                    if j == w
                        || (k > 0 && (at + 1) % k == 0)
                        || names[self.sorted[v + j]] as usize != at + 1
                    {
                        break;
                    }
                }
                let width = j - start;
                fragments += 1;
                if width >= 16 {
                    large += width;
                    long += 1;
                }
            }
        });
        for i in 0..m {
            assert_eq!(e[names[i] as usize], (names[self.back[i]], self.code[i]));
        }
        let start = names[self.root];
        let mut q = start;
        let mut ids = vec![];
        loop {
            let (r, c) = e[q as usize];
            ids.push(c);
            assert!(ids.len() <= m);
            q = r;
            if q == start {
                break;
            }
        }
        let mut out = Vec::with_capacity(t.n + 16);
        'repeat: loop {
            for &id in ids.iter().rev() {
                out.extend_from_slice(t.word(id as usize));
                if out.len() >= t.n {
                    out.truncate(t.n);
                    break 'repeat;
                }
            }
        }
        (
            Stats {
                m,
                runs: self.end.len() - 1,
                letters,
                space,
                tails,
                bands,
                fragments,
                large,
                long,
                bits,
                old,
                wide: usize::from(t.lens.len() > (u32::MAX >> bits).min(65535) as usize),
                codes: t.lens.len(),
                cycle: ids.len(),
            },
            out,
        )
    }
}
struct Stats {
    m: usize,
    runs: usize,
    letters: usize,
    space: usize,
    tails: usize,
    bands: usize,
    fragments: usize,
    large: usize,
    long: usize,
    bits: u32,
    old: u32,
    wide: usize,
    codes: usize,
    cycle: usize,
}
fn check(s: &mut Supply, l: &[u8], p: usize, h: usize) -> usize {
    s.arbitrary(l, p as u32, h as u32);
    let z = Truth::new(s, l, p, h);
    // The backward dense reference elsewhere here only agrees if the
    // marked period divides n. The reader repeats the forward rotation.
    let mut psi: Vec<_> = (0..l.len()).collect();
    psi.sort_by_key(|&i| l[i]);
    let mut q = p;
    let raw: Vec<_> = (0..l.len())
        .map(|_| {
            q = psi[q];
            l[q]
        })
        .collect();
    assert_eq!(s.walk(), raw);
    for k in [0, 16, 32] {
        let (_, v) = z.physical(s, l, k);
        assert_eq!(raw, v);
    }
    z.u.len()
}
#[test]
fn all_short() {
    let mut s = Supply::default();
    for (q, nmax) in [(2usize, 10), (3, 7)] {
        let mut cases = 0usize;
        let mut arrows = 0;
        for n in 1..=nmax {
            for mut j in 0..q.pow(n) {
                let l: Vec<u8> = (0..n)
                    .map(|_| {
                        let a = j % q;
                        j /= q;
                        (a * 255 / (q - 1)) as u8
                    })
                    .collect();
                for p in 0..n as usize {
                    for h in [1, 2, 4, 8, 16] {
                        arrows += check(&mut s, &l, p, h);
                        cases += 1;
                    }
                }
            }
        }
        eprintln!("q {q} cases {cases} arrows {arrows}");
    }
}
#[test]
fn capped() {
    let mut s = Supply::default();
    for n in [17usize, 126, 127, 128, 255, 4096] {
        for q in 0..5 {
            let l: Vec<u8> = (0..n)
                .map(|i| match q {
                    0 => 0,
                    1 => (i % 2) as u8,
                    2 => u8::from(i >= n / 2),
                    3 => ((i / 16) % 8) as u8,
                    _ => u8::from(i == n / 2),
                })
                .collect();
            for p in [0, 1, n / 2, n - 2, n - 1] {
                for h in [1, 2, 4, 8, 16] {
                    check(&mut s, &l, p, h);
                }
            }
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let raw = std::fs::read(&args[2]).unwrap();
    let k = Kernels::detect();
    let mut s = Supply::default();
    let mut total = 0;
    let mut ii = 0;
    let mut sum = 0;
    let combined = std::cell::Cell::new(0u32);
    println!("block\th\tK\tn\tm\truns\tletters\tspace\ttails\tbands\tfragments\tlarge\tlong\tbits\told\twide\tcodes\tcycle");
    lap::scan(
        &data,
        |b| {
            s.front(b, k);
            let l = s.column_bytes();
            let mut out = vec![];
            for h in [8, 16] {
                s.construct(b.orig_ptr, h);
                let z = Truth::new(&s, &l, b.orig_ptr as usize, h as usize);
                let origin = s.walk().to_vec();
                for cap in [0usize, 32, 64, 128, 256, 512, 1024] {
                    let (a, bytes) = z.physical(&s, &l, cap);
                    assert_eq!(bytes, origin);
                    if cap == 0 {
                        out.clear();
                        mibz2::rle::unrle(&bytes, &mut out, k).unwrap();
                        assert!(raw[total..total + out.len()] == out);
                        assert_eq!(mibz2::crc::crc32(&out, k), b.crc);
                    }
                    print!("{}\t{h}\t{cap}\t{}", ii, l.len());
                    for x in [
                        a.m,
                        a.runs,
                        a.letters,
                        a.space,
                        a.tails,
                        a.bands,
                        a.fragments,
                        a.large,
                        a.long,
                        a.bits as usize,
                        a.old as usize,
                        a.wide,
                        a.codes,
                        a.cycle,
                    ] {
                        print!("\t{x}");
                    }
                    println!();
                }
            }
            sum = fold(sum, &out);
            total += out.len();
            ii += 1;
            combined.set(combined.get().rotate_left(1) ^ b.crc);
        },
        |end| assert_eq!(combined.replace(0), end),
    );
    assert_eq!(raw.len(), total);
    eprintln!("n={total} blocks={ii} fold={sum}");
}
