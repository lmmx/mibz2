#![forbid(unsafe_code)]
use std::{fs, time::Instant};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    let expected = fs::read(&args[2]).unwrap();
    let check = args[3] == "check";
    if check {
        for at in [0, 10, 100, data.len() / 2, data.len() - 6] {
            let mut bad = data.clone();
            bad[at] ^= 0x40;
            assert_eq!(
                mibz2::diagnostic(&bad, false),
                mibz2::diagnostic(&bad, true)
            );
        }
        for n in [0, 5, data.len() / 2, data.len() - 1] {
            assert_eq!(
                mibz2::diagnostic(&data[..n], false),
                mibz2::diagnostic(&data[..n], true)
            );
        }
    }
    let four = data.repeat(4);
    for r in 0..if check { 1 } else { 10 } {
        let mut times = [0; 2];
        for i in [r % 2, 1 - r % 2] {
            let start = Instant::now();
            let output = mibz2::direct(&four, i == 1).expect("direct must accept");
            times[i] = start.elapsed().as_nanos();
            assert_eq!(output.len(), expected.len() * 4);
            for part in output.chunks_exact(expected.len()) {
                assert_eq!(part, expected);
            }
        }
        if check {
            println!("exact");
        } else {
            println!("{r}\t{}\t{}", times[0], times[1]);
        }
    }
}
