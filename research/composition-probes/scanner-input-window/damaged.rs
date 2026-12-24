// The program damaged.py runs: `damaged FILE THREADS` writes the decoded bytes to stdout and any
// error to stderr. Build it as a one-file crate whose only dependency is mibz2 by path, once for
// each tree.
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = std::fs::File::open(&args[1]).unwrap();
    let mut reader = mibz2::BzReader::parallel(file, args[2].parse().unwrap());
    let mut out = std::io::stdout().lock();
    if let Err(e) = std::io::copy(&mut reader, &mut out) {
        out.flush().unwrap();
        eprintln!("ERR {e}");
    }
}
