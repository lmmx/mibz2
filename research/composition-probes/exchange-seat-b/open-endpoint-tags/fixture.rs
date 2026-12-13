use mibz2::bwt::{InverseBwt, OpenCells, Plain};
use mibz2::{crc, rle, runs::Runs, Kernels};
use std::{env, fs, path::Path};

fn main() {
    let args: Vec<_> = env::args().collect();
    let column = fs::read(&args[1]).unwrap();
    let primary: u32 = args[2].parse().unwrap();
    let destination = Path::new(&args[3]);
    let kernels = Kernels::detect();
    let mut counts = [0u32; 256];
    for &ch in &column {
        counts[ch as usize] += 1;
    }

    let mut expected = Vec::new();
    Plain::default().invert(&column, &counts, primary, &mut expected);
    let runs = Runs::of_column(&column);
    let mut encoded = Vec::new();
    assert!(OpenCells::default().invert_runs(&runs, column.len(), primary, &mut encoded, kernels));
    assert_eq!(encoded, expected);
    let mut decoded = Vec::new();
    rle::unrle(&encoded, &mut decoded, kernels).unwrap();
    println!("{} {} {:08x}", encoded.len(), decoded.len(), crc::crc32(&decoded, kernels));
    fs::write(destination.join("encoded.bin"), encoded).unwrap();
    fs::write(destination.join("decoded.bin"), decoded).unwrap();
}
