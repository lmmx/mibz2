#![forbid(unsafe_code)]
use std::{env, fs, io::Read, time::Instant};
fn usage() -> [u64; 4] {
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<_> = stat
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    [7, 9, 11, 12].map(|i| fields[i].parse().unwrap())
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let input = fs::read(&a[1]).unwrap();
    let threads = a[3].parse().unwrap();
    let before = usage();
    let start = Instant::now();
    let (mut out, workers) = match a[4].as_str() {
        "public" => (mibz2::decode_parallel(&input, threads).unwrap(), 0),
        "admitted" => mibz2::admitted(&input, threads).unwrap(),
        "forced" => mibz2::forced(&input, threads).unwrap(),
        _ => panic!(),
    };
    let ns = start.elapsed().as_nanos();
    let after = usage();
    let peak = fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let len = out.len();
    let cap = out.capacity();
    let mut reference = fs::File::open(&a[2]).unwrap();
    let mut buf = [0; 65536];
    for chunk in out.chunks(buf.len()) {
        reference.read_exact(&mut buf[..chunk.len()]).unwrap();
        assert!(buf[..chunk.len()] == *chunk);
    }
    assert_eq!(reference.read(&mut buf).unwrap(), 0);
    if let Some(b) = out.first_mut() {
        *b ^= 1;
    }
    std::hint::black_box(&out);
    let drop = Instant::now();
    std::mem::drop(out);
    let free = drop.elapsed().as_nanos();
    let [faults, major, user, sys] = std::array::from_fn(|i| after[i] - before[i]);
    println!("{{\"ns\":{ns},\"free\":{free},\"faults\":{faults},\"major\":{major},\"ut\":{user},\"st\":{sys},\"peak\":{peak},\"len\":{len},\"cap\":{cap},\"workers\":{workers}}}");
}
