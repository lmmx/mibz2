//! Writes the BWT column L of every block of a .bz2 with at least MIN_ROWS rows (65,536: the
//! 233 full Wikidata blocks of MONODROMY's censuses), one raw file per block, in the order and
//! with the same selection as docs/journal/monodromy/2026-11-15-closure-structure/ctree.rs.txt.
//! Not built by the crate. To run:
//!   cp THIS examples/fcs_dump.rs
//!   cargo run --release --example fcs_dump -- corpora/wikidata.bz2 OUT_DIR [MIN_ROWS]
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read");
    let out = std::path::Path::new(&args[2]);
    std::fs::create_dir_all(out).unwrap();
    let min_rows: usize = args.get(3).map_or(65536, |s| s.parse().unwrap());
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
    let mut syms = Vec::new();
    let mut i = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= min_rows {
            std::fs::write(out.join(format!("{i:03}.L")), &ll).unwrap();
            i += 1;
        }
    }
    eprintln!("{i} blocks");
}
