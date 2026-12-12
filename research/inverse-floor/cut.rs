#![forbid(unsafe_code)]
#![allow(dead_code)]
mod erase;
mod graph;
mod lap;
use graph::Graph;
use mibz2::{Kernels, Supply};
use std::{collections::HashSet, fs::File, io::BufReader};
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mut input = BufReader::with_capacity(1 << 20, File::open(&a[2]).unwrap());
    let k = Kernels::detect();
    let mut v = Supply::default();
    let mut block = 0;
    println!("block\tn\thubs\tdistinct\tbytes\twhole\tu\tmin\tcores\tsites\tpool\tborder\ttotal\tinserted\tweak\tbad");
    lap::scan(
        &data,
        |b| {
            let g = Graph::read(&mut input);
            assert_eq!(g.crc, b.crc);
            v.front(b, k);
            v.construct(b.orig_ptr, 16);
            let raw = v.walk();
            assert_eq!(raw.len(), g.n);
            let (offsets, ends) = g.audit(raw);
            let (start, uses) = g.counts();
            let mut set = HashSet::new();
            let mut bytes = 0;
            for w in ends.windows(2) {
                let word = &raw[w[0]..w[1]];
                if set.insert(word) {
                    bytes += word.len();
                }
                assert!(!erase::classify(word).1);
            }
            let (h, d) = (g.hub.len(), set.len());
            let whole = bytes + 4 * (h + d + 1);
            for u in [2, 4, 8, 16] {
                let mut exposed = start.clone();
                // Every ancestor of a useful node has at least as many bytes
                // and admits the same interior, so cut first on multiplicity.
                let mut vals = [[0usize; 6]; 3];
                for i in (1..g.term.len()).rev() {
                    let v = exposed[i];
                    if v == 0 {
                        continue;
                    }
                    let [x, y, n, _] = g.term[i];
                    if uses[i] < u {
                        exposed[x as usize] += v;
                        exposed[y as usize] += v;
                        continue;
                    }
                    let w = &raw[offsets[i]..offsets[i] + n as usize];
                    let cut = erase::interior(w, 8);
                    for (r, min) in vals.iter_mut().zip([8, 16, 32]) {
                        if let Some((a, b)) = cut.filter(|&(a, b)| b - a >= min) {
                            let len = b - a;
                            r[0] += 1;
                            r[1] += v as usize;
                            r[2] += len;
                            r[3] += len * (v as usize);
                            if v == 1 {
                                r[4] += len;
                            }
                        } else if n as usize >= min {
                            r[5] += n as usize * v as usize;
                        }
                    }
                }
                for ([cores, sites, pool, inserted, weak, bad], min) in
                    vals.into_iter().zip([8, 16, 32])
                {
                    let n = g.n;
                    let border = n - inserted;
                    let volume =
                        pool + border + 4 * (cores + 1) + sites * if cores <= 4096 { 4 } else { 8 };
                    println!("{block}\t{n}\t{h}\t{d}\t{bytes}\t{whole}\t{u}\t{min}\t{cores}\t{sites}\t{pool}\t{border}\t{volume}\t{inserted}\t{weak}\t{bad}");
                }
            }
            block += 1;
        },
        |_| {},
    );
    assert_eq!(block, 431);
}
