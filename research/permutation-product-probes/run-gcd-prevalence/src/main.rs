//! Run-gcd quotient prevalence census: per block, the gcd of the BWT column's run lengths.
//!
//! Usage: `run-gcd-prevalence FILE.bz2 [FILE.bz2 ...]` writes one TSV row per block to stdout:
//! `corpus block n r q min_run len1_runs orig_ptr`, then a `#`-prefixed summary per corpus.
#![forbid(unsafe_code)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// `(r, q, min_run, len1_runs)` of the column's canonical runs. `column` must be nonempty.
fn run_stats(column: &[u8]) -> (u64, u64, u64, u64) {
    let mut r = 0u64;
    let mut q = 0u64;
    let mut min_run = u64::MAX;
    let mut len1 = 0u64;
    let mut i = 0usize;
    while i < column.len() {
        let mut j = i + 1;
        while j < column.len() && column[j] == column[i] {
            j += 1;
        }
        let t = (j - i) as u64;
        r += 1;
        q = gcd(q, t);
        min_run = min_run.min(t);
        len1 += u64::from(t == 1);
        i = j;
    }
    (r, q, min_run, len1)
}

fn main() {
    let k = Kernels::detect();
    println!("corpus\tblock\tn\tr\tq\tmin_run\tlen1_runs\torig_ptr");
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        let data = std::fs::read(&path).expect("read bz2 file");
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let (mut blocks, mut bytes, mut q_gt1_blocks, mut q_gt1_bytes) = (0u64, 0u64, 0u64, 0u64);
        let (mut runs, mut len1_total) = (0u64, 0u64);
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let n = ll.len() as u64;
            let (r, q, min_run, len1) = run_stats(&ll);
            println!(
                "{name}\t{blocks}\t{n}\t{r}\t{q}\t{min_run}\t{len1}\t{}",
                b.orig_ptr
            );
            blocks += 1;
            bytes += n;
            runs += r;
            len1_total += len1;
            if q > 1 {
                q_gt1_blocks += 1;
                q_gt1_bytes += n;
            }
            syms = b.syms;
        }
        println!(
            "# {name}: blocks {blocks}, bytes {bytes}, runs {runs}, len1_runs {len1_total}, \
             q>1 blocks {q_gt1_blocks}, q>1 bytes {q_gt1_bytes}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_on_small_columns() {
        // Receipt falsifier: equal histogram, gcd one.
        assert_eq!(run_stats(&[0, 1, 0, 1]), (4, 1, 1, 4));
        // Uniform expansion by three of [a, b, a].
        assert_eq!(run_stats(b"aaabbbaaa"), (3, 3, 3, 0));
        assert_eq!(run_stats(b"aabbbb"), (2, 2, 2, 0));
        assert_eq!(run_stats(b"x"), (1, 1, 1, 1));
    }

    #[test]
    fn expansion_multiplies_gcd() {
        let base = b"abbcccaab";
        for q in 1..6usize {
            let col: Vec<u8> = base
                .iter()
                .flat_map(|&c| std::iter::repeat_n(c, q))
                .collect();
            let (r, g, min_run, _) = run_stats(&col);
            assert_eq!((r, g, min_run), (5, q as u64, q as u64));
        }
    }
}
