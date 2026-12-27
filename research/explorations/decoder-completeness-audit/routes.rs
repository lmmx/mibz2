// Direct, pre-RLE1 observations. Compile with the library's trace feature.
use mibz2::bwt::{ForcedOpenCells, InverseBwt, OpenCells};
use std::io::{self, Read, Write};

fn main() {
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    assert_eq!(&data[..3], b"BZh");
    let level = u32::from(data[3] - b'0');
    let mut bits = mibz2::bits::Bits::at(&data, 32);
    let mibz2::block::Item::Block(b) =
        mibz2::block::read_item(&mut bits, level, Vec::new()).unwrap()
    else {
        panic!("one block required");
    };
    assert!(!bits.overran());
    let k = mibz2::Kernels::detect();
    let (mut column, mut counts) = (Vec::new(), [0; 256]);
    let n = mibz2::mtf::mtf(&b, &mut column, &mut counts, k).unwrap();
    assert!((b.orig_ptr as usize) < n);
    let mut freq = [0; 256];
    for &c in &column {
        freq[c as usize] += 1;
    }
    assert_eq!(counts, freq);
    let mut runs = mibz2::runs::Runs::default();
    assert_eq!(mibz2::runs::front(&b, &mut runs, k), Ok(n));
    let mut plain = Vec::new();
    mibz2::bwt::Plain::default().invert(&column, &counts, b.orig_ptr, &mut plain);
    let mut normal = OpenCells::default();
    let mut forced = ForcedOpenCells::default();
    let mut observed = Vec::new();
    assert!(normal.invert_runs(&runs, n, b.orig_ptr, &mut observed, k));
    assert_eq!(observed, plain);
    assert!(forced.invert_runs(&runs, n, b.orig_ptr, &mut observed, k));
    assert_eq!(observed, plain);
    // For OpenCellsOf, took_cells() returns self.took, set on successful Open.
    eprintln!(
        "{} {} {} {} {}",
        bits.bit_pos(),
        b.syms.len(),
        mibz2::runs::takes_runs(&b),
        normal.took_cells(),
        forced.took_cells()
    );
    io::stdout().write_all(&column).unwrap();
    io::stdout().write_all(&observed).unwrap();
}
