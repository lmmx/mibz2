//! Staged only: `inflate fresh|kept WORKERS FILE`: the second call's summed plan and emit time, one JSON line.
use mibz2::edge::{self, LOG};
use mibz2::placed::contiguous::try_decode_into;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (d, w) = (std::fs::read(&a[2]).unwrap(), a[1].parse::<usize>().unwrap());
    let room = 900 << 20;
    let mut v = vec![0u8; room];
    let n = try_decode_into(&d, &mut v, w).unwrap();
    if a[0] == "fresh" {
        drop(v);
        v = vec![0u8; room];
    }
    LOG.lock().unwrap().clear();
    let t = edge::now();
    assert_eq!(try_decode_into(&d, &mut v, w), Some(n));
    let wall = (edge::now() - t) as f64 / 1e6;
    let log = LOG.lock().unwrap();
    let sum = |k: u8| log.iter().filter(|r| r.1 == k).map(|r| (r.3 - r.2) as f64 / 1e6).sum::<f64>();
    println!("{{\"arm\":\"{}\",\"w\":{w},\"wall\":{wall:.3},\"plan\":{:.3},\"emit\":{:.3},\"n\":{n}}}", a[0], sum(0), sum(1));
}
