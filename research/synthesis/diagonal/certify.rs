// Separate path guard outside all earlier timed runs.
use mibz2::pooled::{block_magics, decode_pooled_with_reuse};
fn main() {
    let mut args = std::env::args().skip(1);
    let x = std::fs::read(args.next().unwrap()).unwrap();
    let gold = std::fs::read(args.next().unwrap()).unwrap();
    let b = x.repeat(4);
    let mut ends = Vec::new();
    let mut pos = 0;
    for n in args.map(|x| x.parse::<usize>().unwrap()) {
        pos += n;
        ends.push(pos);
    }
    assert_eq!(ends.len(), 431);
    assert_eq!(pos, gold.len());
    for workers in [1usize, 3, 9] {
        assert_eq!(block_magics(&b, workers).len(), 1724);
        let mut i = 0;
        let mut j = 0;
        let check = decode_pooled_with_reuse(&b, (workers + 1).max(4), workers, false, |out| {
            let end = ends[i % 431];
            assert!(out == &gold[j..end]);
            j = end % gold.len();
            i += 1;
        })
        .unwrap();
        assert!(!check.fallback && i == 1724 && j == 0);
        println!(
            "workers {workers} blocks {i} pool fallback {} identical bytes {}",
            check.fallback,
            4 * pos
        );
    }
}
