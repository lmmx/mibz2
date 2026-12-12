#![forbid(unsafe_code)]
use mibz2::{BzReader, Kernels};
use std::{env, fs, io::Cursor, io::Read};
fn main() {
    let a: Vec<_> = env::args().collect();
    let mut b = Vec::new();
    let d = fs::read(&a[1]).unwrap();
    let mut r = BzReader::parallel_workers(
        Cursor::new(d),
        3,
        3 * mibz2::parallel::SLOTS_PER_THREAD,
        Kernels::detect(),
        true,
    );
    let verdict = r.read_to_end(&mut b);
    fs::write(&a[3], &b).unwrap();
    if let Err(e) = verdict {
        println!("{e:?} {}", b.len());
        std::process::exit(3);
    }
}
