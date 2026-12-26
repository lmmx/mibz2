//! Silent on success except checks. No time source. Caller supplies the full reference bytes.
#![forbid(unsafe_code)]

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    let plain = std::fs::read(&a[3]).unwrap();
    match a[1].as_str() {
        "visit" => {
            let lo: usize = a[4].parse().unwrap();
            let hi: usize = a[5].parse().unwrap();
            mibz2::placed::contiguous::strip_visit(&data, &plain, lo..hi);
        }
        "whole" => {
            let workers = a[4].parse().unwrap();
            let machine = mibz2::parallel::Machine::of(workers, 2, 20 << 20);
            let out = mibz2::parallel::with_machine(machine, || {
                mibz2::parallel::with_general_from(2, || mibz2::decode_parallel(&data, workers))
            })
            .unwrap();
            assert!(out == plain);
            println!("whole: {} bytes OK, {workers} threads", plain.len());
        }
        _ => panic!("expected visit or whole"),
    }
}
