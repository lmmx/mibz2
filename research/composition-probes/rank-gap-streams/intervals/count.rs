#[path = "../columns.rs"]
mod columns;
mod intervals;
use intervals::{cost, Table, K};
use std::io::{self, BufRead};

fn fields(t: &Table, k: usize, base: [usize; 3]) -> Vec<usize> {
    let h = cost(t.spans.iter().filter(|s| s.len >= k));
    let whole = t.select(k, false);
    let pieces = t.select(k, true);
    t.check(k, &whole);
    t.check(k, &pieces);
    let a = cost(whole.iter());
    let b = cost(pieces.iter());
    assert!(a[1] <= b[1] && b[1] <= h[1] && h[1] <= base[1] && base[1] <= t.m);
    let mut v = vec![t.m];
    for c in [base, h, a, b] {
        v.extend(c);
    }
    v
}

fn tab(v: &[usize]) -> String {
    v.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("\t")
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("small") => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let mut ns = line.split_whitespace();
                let limit = ns.next().unwrap().parse().unwrap();
                let p = ns.next().unwrap().parse().unwrap();
                let l = ns.map(|x| x.parse::<u8>().unwrap()).collect::<Vec<_>>();
                let t = Table::new(&l, p, limit);
                let base = cost(t.spans.iter());
                let all: Vec<_> = K.into_iter().flat_map(|k| fields(&t, k, base)).collect();
                println!("{}", tab(&all));
            }
        }
        Some("corpus") => {
            println!("block\tk\tm\teligible_groups\teligible_rows\teligible_labels\th_groups\th_rows\th_labels\twhole_groups\twhole_rows\twhole_labels\tpieces_groups\tpieces_rows\tpieces_labels");
            columns::visit(|block, l, p, c| {
                let t = Table::new(l, p, 16);
                assert_eq!(t.m, c[6]);
                let base = cost(t.spans.iter());
                for k in K {
                    println!("{block}\t{k}\t{}", tab(&fields(&t, k, base)));
                }
            });
        }
        _ => panic!("small or corpus"),
    }
}
