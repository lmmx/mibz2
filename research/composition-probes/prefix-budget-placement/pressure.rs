//! Standalone validation child in the staged transfer build only.
#![forbid(unsafe_code)]
use std::io::{self, Write};

fn main() {
    let a: Vec<_> = std::env::args().collect();
    let bytes = std::fs::read(&a[2]).unwrap();
    let width = a[3].parse().unwrap();
    let (out, workers) = match a[1].as_str() {
        "shipped" => (mibz2::decode_parallel(&bytes, width).unwrap(), 0),
        mode @ ("placed" | "recover") => {
            let limit = if mode == "placed" {
                usize::MAX
            } else {
                48 << 20
            };
            let (out, w) =
                mibz2::placed::contiguous::budget::probe(&bytes, width, width, limit).unwrap();
            assert_eq!(w, if mode == "placed" { width.min(8) } else { 0 });
            (out, w)
        }
        _ => panic!("unexpected arm"),
    };
    eprintln!(
        "width={workers} size={} capacity={}",
        out.len(),
        out.capacity()
    );
    io::stdout().lock().write_all(&out).unwrap();
}
