//! A full-table structural oracle. No specialised inversion or timing.
#![forbid(unsafe_code)]
use mibz2::{block, bwt, mtf, stream, Kernels};
use std::io::{self, BufRead};

fn coverage(symbols: &block::Symbols, n: usize) {
    let mut last = Vec::new();
    let mut counts = [0; 256];
    assert_eq!(
        mtf::mtf(symbols, &mut last, &mut counts, Kernels::detect()).unwrap(),
        n
    );
    let mut tt = bwt::TVector::default();
    bwt::build(&last, &counts, &mut tt);
    let mut raw = Vec::new();
    bwt::walk(&tt, symbols.orig_ptr, &mut raw);

    // Supply the entire permutation and all distances from L run boundaries.
    let mut next: Vec<usize> = (0..n).collect();
    next.sort_by_key(|&i| last[i]);
    let mut slack = Vec::with_capacity(n);
    let mut start = 0;
    let mut runs = 0;
    for end in 1..=n {
        if end == n || last[end] != last[start] {
            runs += 1;
            slack.extend((start..end).map(|i| (i - start, end - 1 - i)));
            start = end;
        }
    }
    let mut p = symbols.orig_ptr as usize;
    let mut orbit = vec![p];
    for &b in &raw {
        p = next[p];
        assert_eq!(last[p], b);
        orbit.push(p);
    }
    let (mut i, mut literals, mut copies, mut jumps) = (0, 0, 0, 0);
    while runs <= 64 && i < n && literals < 1024 {
        let (mut lo, mut hi) = (n, n);
        let mut step = 0;
        for k in 1..=32.min(n - i).min(1024 - literals) {
            let y = orbit[i + k];
            lo = lo.min(slack[y].0);
            hi = hi.min(slack[y].1);
            let dx = y.abs_diff(orbit[i]);
            let extra = if dx == 0 {
                n
            } else if y > orbit[i] {
                hi / dx
            } else {
                lo / dx
            };
            let count = extra.min((n - i) / k - 1);
            if count != 0 {
                step = (count + 1) * k;
                assert_eq!(&raw[i + k..i + step], &raw[i..i + step - k]);
                assert_eq!(orbit[i + step].abs_diff(y), dx * count);
                literals += k;
                copies += k * count;
                jumps += 1;
                break;
            }
        }
        if step == 0 {
            step = 1;
            literals += 1;
        }
        i += step;
    }
    assert_eq!(literals + copies, i);
    println!(
        "{n}\t{runs}\t{literals}\t{copies}\t{jumps}\t{}",
        i == n && 100 * copies >= 95 * n
    );
}

fn main() {
    // Input from the training half of the route census.
    println!("file\tid\tn\tmaximal\tliteral\tcopied\tjumps\teligible");
    for line in io::stdin().lock().lines().skip(1) {
        let row = line.unwrap();
        let f: Vec<_> = row.split('\t').collect();
        let num = |idx: usize| f[idx].parse::<usize>().unwrap();
        let (id, group, n, r) = (num(1), num(3), num(4), num(7));
        let group = if f[0] == "wikidata" { group } else { id };
        if r == 0 || 64 * r >= n || group % 3 == 2 {
            continue;
        }
        let dir = if f[0] == "wikidata" {
            "corpora"
        } else {
            "research/composition-probes/a6b-aos6fp-ship-i9/corpora"
        };
        let data = std::fs::read(format!("{dir}/{}.bz2", f[0])).unwrap();
        let mut sc = stream::Scanner::new(stream::SliceSource(&data));
        let mut syms = Vec::new();
        for j in 0..=id {
            let stream::Event::Block { bit, symbols, .. } = sc.next(syms).unwrap() else {
                panic!("short input");
            };
            if j == id {
                assert_eq!(bit as usize, num(2));
                print!("{}\t{id}\t", f[0]);
                coverage(&symbols, n);
            }
            syms = symbols.syms;
        }
    }
}
