#![forbid(unsafe_code)]
#![allow(dead_code)]
mod erase;
mod graph;
mod lap;
use graph::Graph;
use mibz2::Kernels;
use std::{
    collections::HashSet,
    fs::File,
    io::{BufReader, Read},
};
fn number(r: &mut impl Read) -> usize {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).unwrap();
    u32::from_le_bytes(b) as usize
}
fn common(a: &[u8], b: &[u8], rev: bool) -> usize {
    if rev {
        a.iter()
            .rev()
            .zip(b.iter().rev())
            .take_while(|(x, y)| x == y)
            .count()
    } else {
        a.iter().zip(b).take_while(|(x, y)| x == y).count()
    }
}
fn matches(words: &[&[u8]], order: &[usize], rev: bool) -> Vec<usize> {
    let mut best = vec![0; words.len()];
    for ids in order.windows(2) {
        let a = ids[0];
        let b = ids[1];
        let k = common(words[a], words[b], rev);
        best[a] = best[a].max(k);
        best[b] = best[b].max(k);
    }
    best
}
#[derive(Default)]
struct Occupancy<'a> {
    pool: usize,
    border: usize,
    sites: usize,
    dict: HashSet<&'a [u8]>,
}
impl<'a> Occupancy<'a> {
    fn extend(&mut self, x: &'a [u8]) {
        if let Some((a, b)) = erase::interior(x, 8) {
            let code = &x[a..b];
            if self.dict.insert(code) {
                self.pool += code.len();
            }
            self.border -= b - a;
            self.sites += 1;
        }
    }
    fn price(&self) -> usize {
        self.pool
            + self.border
            + 4 * (self.dict.len() + 1)
            + self.sites * if self.dict.len() <= 4096 { 4 } else { 8 }
    }
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mut r = BufReader::with_capacity(1 << 20, File::open(&a[2]).unwrap());
    let k = Kernels::detect();
    let mut block = 0;
    println!("id\tn\thubs\tmin\tadj\tprefix\tsuffix\tjoint\tholes\tseams\tinside\tacross\tinside_pool\tacross_pool\tinside_border\tacross_border\tinside_sites\tacross_sites");
    lap::scan(
        &data,
        |b| {
            let g = Graph::read(&mut r);
            assert_eq!(g.crc, b.crc);
            let h = g.hub.len();
            let n = g.n;
            let ranks: Vec<_> = (0..h).map(|_| (number(&mut r), number(&mut r))).collect();
            assert!(ranks.windows(2).all(|p| p[0].0 < p[1].0));
            let widths: Vec<_> = (0..g.term.len()).map(|_| number(&mut r)).collect();
            let mut l = vec![];
            let mut c = [0; 256];
            mibz2::mtf::mtf(b, &mut l, &mut c, k).unwrap();
            let mut index = [0; 256];
            let mut t = 0;
            for i in 0..256 {
                index[i] = t;
                t += c[i] as usize;
            }
            assert_eq!(n, t);
            let mut next = vec![0; n];
            for (i, &ch) in l.iter().enumerate() {
                next[index[ch as usize]] = i;
                index[ch as usize] += 1;
            }
            let mut raw = Vec::with_capacity(n);
            let mut rows = Vec::with_capacity(n);
            let mut w = vec![0; n];
            let mut i = 0;
            while i < n {
                let mut j = i + 1;
                while j < n && l[i] == l[j] {
                    j += 1;
                }
                w[i..j].fill(j - i);
                i = j;
            }
            let mut p = b.orig_ptr as usize;
            for _ in 0..n {
                rows.push(p);
                p = next[p];
                raw.push(l[p]);
            }
            assert_eq!(p, b.orig_ptr as usize);
            let mut colour = vec![0; n];
            g.trace(|i, at| {
                let x = g.term[i][0] as usize;
                let q = at + g.term[x][2] as usize;
                assert_eq!(widths[i], w[next[rows[q]]]);
                colour[q] = widths[i];
            });
            let (_, ends) = g.audit(&raw);
            let mut m = g.root;
            let mut order = vec![0; h];
            let mut words = vec![&raw[0..0]; h];
            for pair in ends.windows(2) {
                order[m] = rows[pair[0]];
                words[m] = &raw[pair[0]..pair[1]];
                m = g.hub[m][3] as usize;
            }
            for &(pos, j) in &ranks {
                assert_eq!(order[j], pos);
            }
            let mut ids: Vec<_> = ranks.iter().map(|&(_, j)| j).collect();
            for pair in ids.windows(2) {
                let a = words[pair[0]];
                let b = words[pair[1]];
                let m = a.len().min(b.len());
                assert!(a[..m] <= b[..m]);
            }
            let adj = matches(&words, &ids, false);
            ids.sort_unstable_by_key(|&i| words[i]);
            let pre = matches(&words, &ids, false);
            ids.sort_unstable_by(|&i, &j| words[i].iter().rev().cmp(words[j].iter().rev()));
            let suf = matches(&words, &ids, true);
            let mut inside = Occupancy {
                border: n,
                ..Default::default()
            };
            let mut across = Occupancy {
                border: n,
                ..Default::default()
            };
            let mut seams = 0;
            let mut last = 0;
            let mut orig = 0;
            let mut e = 1;
            for i in 0..=n {
                if i == n || colour[i] <= 8 {
                    inside.extend(&raw[last..i]);
                    across.extend(&raw[orig..i]);
                    last = i + 1;
                    orig = i + 1;
                }
                if i == ends[e] {
                    if i < n && i > last {
                        seams += 1;
                        inside.extend(&raw[last..i]);
                        last = i;
                    }
                    e += 1;
                }
            }
            for min in [8, 16, 32] {
                let pay = |x: usize| if x >= min { x } else { 0 };
                let (mut a, mut p, mut s, mut j, mut holes) = (n, n, n, n, 0);
                for i in 0..h {
                    assert!(adj[i] <= pre[i]);
                    a -= pay(adj[i]);
                    p -= pay(pre[i]);
                    s -= pay(suf[i]);
                    j -= (pay(pre[i]) + pay(suf[i])).min(words[i].len());
                    holes += usize::from(adj[i] < pre[i]);
                }
                println!("{block}\t{n}\t{h}\t{min}\t{a}\t{p}\t{s}\t{j}\t{holes}\t{seams}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",inside.price(),across.price(),inside.pool,across.pool,inside.border,across.border,inside.sites,across.sites);
            }
            block += 1;
        },
        |_| {},
    );
    assert_eq!(block, 431);
}
