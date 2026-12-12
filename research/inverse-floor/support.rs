#![forbid(unsafe_code)]
#![allow(dead_code)]
mod graph;
mod meetings;
mod peaks;
use meetings::Meetings;
use peaks::*;
use std::{fs::File, io::BufReader};
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let mut input = BufReader::with_capacity(1 << 20, File::open(&a[1]).unwrap());
    println!("block\tn\tm\tq\tk\tprefix\tsuffix\tliteral\tleft\tright\tleft_calls\tright_calls\truns\tops\tpool\tmin_payload\tindexed");
    for block in 0..431 {
        let data = Meetings::read(&mut input);
        let w = data.words();
        let n = data.raw.len();
        let m = w.len();
        let left = Path::new(&w, data.start_order.clone(), false);
        let ks = [2, 4, 8, 16, 32];
        let ps = ks.map(|k| left.cover(k));
        for q in [0usize, 1, 4, usize::MAX] {
            let right = compare_ends(&w, &data.end_order, q);
            for (p, k) in ps.iter().zip(ks) {
                let s = right.cover(k);
                let (mut l, mut r) = (vec![0; m], vec![0; m]);
                let (mut literal, mut gap, mut ops, mut runs, mut lp, mut rp) =
                    (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
                for (i, &x) in w.iter().enumerate() {
                    let (u, v) = split(x, p[i].reach, s[i].reach, 8);
                    if u != 0 {
                        assert!(w[p[i].host].starts_with(&x[..u]));
                        l[p[i].host] = l[p[i].host].max(u);
                        lp += 1;
                        if gap > 0 {
                            runs += 1;
                            ops += gap.div_ceil(32);
                            gap = 0;
                        }
                        ops += u.div_ceil(32);
                    }
                    let mid = x.len() - u - v;
                    gap += mid;
                    literal += mid;
                    if v != 0 {
                        assert!(w[s[i].host].ends_with(&x[x.len() - v..]));
                        r[s[i].host] = r[s[i].host].max(v);
                        rp += 1;
                        if gap > 0 {
                            runs += 1;
                            ops += gap.div_ceil(32);
                            gap = 0;
                        }
                        ops += v.div_ceil(32);
                    }
                }
                if gap > 0 {
                    runs += 1;
                    ops += gap.div_ceil(32);
                }
                let p = l.iter().sum::<usize>();
                let s = r.iter().sum::<usize>();
                let a = l.iter().filter(|&&x| x > 0).count();
                let b = r.iter().filter(|&&x| x > 0).count();
                assert!(a * k <= m && b * k <= m && p * k <= n && s * k <= n);
                let raw = p + s + literal;
                let sep = runs + a + b;
                let budget = raw + sep + 4 * ops + 32;
                // Explicit inversion: 8-byte range per unit with 4-byte pointers per site plus literal origin.
                let indexed = budget + 8 * (sep + 1) + 4 * (lp + rp + runs);
                let d = if q == usize::MAX { 99 } else { q };
                println!("{block}\t{n}\t{m}\t{d}\t{k}\t{p}\t{s}\t{literal}\t{a}\t{b}\t{lp}\t{rp}\t{runs}\t{ops}\t{raw}\t{budget}\t{indexed}");
            }
        }
    }
}
