// A direct call includes allocation, scanning, planning, validation and finishing.
// Public dispatch may bypass the changed path inside a CPU-limited container.
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn main() {
    let a: Vec<_> = std::env::args().collect();
    let compressed = std::fs::read(&a[1]).unwrap();
    let oracle = std::fs::read(&a[2]).unwrap();
    println!("ready");
    io::stdout().flush().unwrap();
    for cmd in io::stdin().lock().lines() {
        let workers: usize = cmd.unwrap().parse().unwrap();
        let start = Instant::now();
        let (bytes, refused) = mibz2::placed::contiguous::decode_direct_within(
            &compressed,
            workers,
            usize::MAX,
            usize::MAX,
        )
        .unwrap();
        let ns = start.elapsed().as_nanos();
        assert!(!refused, "fell back");
        assert!(bytes == oracle, "wrong bytes");
        drop(bytes);
        println!("{ns}");
        io::stdout().flush().unwrap();
    }
}
