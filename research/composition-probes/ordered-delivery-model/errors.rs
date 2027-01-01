//! Untimed differential checks on the exact libraries used during collection.
#![forbid(unsafe_code)]
use mibz2::{BzReader, Kernels};
use std::io::{Cursor, Read, Write};

fn main() {
    let arg: Vec<_> = std::env::args().collect();
    let bytes = std::fs::read(&arg[1]).unwrap();
    let workers = arg[2].parse::<usize>().unwrap();
    #[cfg(experiment)]
    {
        mibz2::dose_model::configure(&arg[3]);
        mibz2::trace::set_level(2);
    }
    let mut r = BzReader::parallel_workers(Cursor::new(bytes), workers,
        if arg[3] == "narrow" {workers} else {4 * workers}, Kernels::detect(), true);
    let mut buf = vec![0; 1 << 16];
    let mut output = std::io::stdout().lock();
    loop {
        match r.read(&mut buf) {
            Ok(0) => { eprintln!("EOF"); break; }
            Ok(n) => output.write_all(&buf[..n]).unwrap(),
            Err(e) => { eprintln!("{:?} {:?}", e.kind(), e.get_ref()); break; }
        }
    }
}
