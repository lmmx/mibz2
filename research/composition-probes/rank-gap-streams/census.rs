// Independent model using *full* FL positions and run-start subtraction.
// No reuse of either arena builder or the retained-coordinate equation.
mod columns;
use std::io::{self, BufRead};

fn counts(limit: usize, p: usize, l: &[u8]) -> [usize; 12] {
    assert!(p < l.len());
    let mut base = [0; 256];
    for &c in l {
        base[c as usize] += 1;
    }
    let mut end = 0;
    for x in &mut base {
        end += *x;
        *x = end - *x;
    }
    let (mut runs, mut cap, mut raw_strips, mut thin_runs) = (0, 0, 0, 0);
    let (mut m, mut mark, mut x) = (0, 0, 0);
    let mut d = Vec::new();
    let mut b = Vec::new();
    while x < l.len() {
        let c = l[x] as usize;
        let mut y = x + 1;
        while y < l.len() && l[y] == l[x] {
            y += 1;
        }
        let w = y - x;
        let to = base[c];
        base[c] += w;
        runs += 1;
        cap += w.div_ceil(127);
        if w <= limit {
            m += w;
            mark += p.min(y).saturating_sub(x);
            thin_runs += 1;
        } else {
            raw_strips += 1;
            if (x..y).contains(&p) {
                m += 1;
                thin_runs += 1;
                if x < p {
                    d.push((x, p - x));
                    b.push((to, p - x));
                }
                if p + 1 < y {
                    d.push((p + 1, y - p - 1));
                    b.push((to + p + 1 - x, y - p - 1));
                }
            } else {
                d.push((x, w));
                b.push((to, w));
            }
        }
        x = y;
    }
    b.sort_unstable();
    let mut widest = 0;
    let mut scan = |v: &[(usize, usize)]| {
        let (mut gaps, mut end, mut rows) = (0, 0, 0);
        for &(start, w) in v.iter().chain([(l.len(), 0)].iter()) {
            assert!(start >= end);
            widest = widest.max(w).max(start - end);
            gaps += usize::from(start != end);
            rows += start - end;
            end = start + w;
        }
        assert_eq!(rows, m);
        gaps
    };
    let (a_gaps, b_gaps) = (scan(&d), scan(&b));
    assert!(mark < m);
    let nodes = d.len() + a_gaps + b_gaps;
    [
        l.len(),
        runs,
        cap,
        raw_strips,
        thin_runs,
        m,
        mark,
        d.len(),
        a_gaps,
        b_gaps,
        widest,
        nodes,
    ]
}

fn emit(c: [usize; 12]) {
    println!("{}", c.map(|x| x.to_string()).join("\t"));
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("small") => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let mut xs = line.split_whitespace();
                let k = xs.next().unwrap().parse().unwrap();
                let p = xs.next().unwrap().parse().unwrap();
                let l: Vec<u8> = xs.map(|s| s.parse().unwrap()).collect();
                emit(counts(k, p, &l));
            }
        }
        Some("corpus") => {
            println!("block\tn\truns\tcap127\traw_strips\tthin_runs\tm\tmark\tstrips\tdomain_gaps\timage_gaps\twidest\tnodes");
            columns::visit(|id, l, p, cost| {
                let c = counts(16, p, l);
                // cost-map mtf_runs counts CAP=127 records, not maximal runs.
                assert_eq!(
                    [c[0], c[2], c[5], c[7], c[11]],
                    [cost[2], cost[5], cost[6], cost[7], cost[8]],
                    "block {id}"
                );
                print!("{id}\t");
                emit(c);
            });
        }
        _ => panic!("census small|corpus"),
    }
}
