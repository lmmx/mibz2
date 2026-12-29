//! Training-only universal envelope. O(r + alphabet) per block for ALL singletons.
#![forbid(unsafe_code)]
use mibz2::{
    runs::{self, Runs},
    stream::{Event, Scanner, SliceSource},
    Kernels,
};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let file = std::fs::read_to_string(&args[2]).unwrap();
    let wanted: Vec<_> = file
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            (fields[3].starts_with("open_") && fields[4] == "id")
                .then(|| fields[1].parse::<u64>().unwrap())
        })
        .collect();
    assert_eq!(wanted.len(), 117);
    let k = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut r = Runs::default();
    let mut syms = Vec::new();
    let mut count = [0usize; 256];
    let mut which = 0;
    while let Event::Block {
        index, symbols: b, ..
    } = scanner.next(syms).unwrap()
    {
        if index == wanted[which] {
            let n = runs::front(&b, &mut r, k).unwrap();
            let a = r.records();
            let mut f = [0; 257];
            for &v in a {
                f[1 + usize::from(v >> 8)] += usize::from(v & 255);
            }
            for i in 0..256 {
                f[i + 1] += f[i];
            }
            let (mut i, mut x) = (0, 0usize);
            while i < a.len() {
                let c = usize::from(a[i] >> 8);
                let mut y = x;
                while i < a.len() && usize::from(a[i] >> 8) == c {
                    y += usize::from(a[i] & 255);
                    i += 1;
                }
                for w in [
                    y.min(f[c]).saturating_sub(x),
                    y.saturating_sub(x.max(f[c + 1])),
                ] {
                    if w <= 16 {
                        count[c] += w;
                    }
                }
                x = y;
            }
            assert_eq!(x, n);
            which += 1;
            if which == wanted.len() {
                break;
            }
        }
        syms = b.syms;
    }
    assert_eq!(which, 117);
    println!("byte\texterior_thin\tpotential_with_mark");
    for (b, w) in count.into_iter().enumerate() {
        println!("{b}\t{w}\t{}", w + which);
    }
}
