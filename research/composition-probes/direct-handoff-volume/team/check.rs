//! Thread identities, job coverage, byte equality and bounded failure tests.
#![forbid(unsafe_code)]
use mibz2::parallel::{self, Machine};
use mibz2::placed::contiguous::{decode_direct_within, trial};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    for mode in &args[3..] {
        if mode == "faults" {
            trial::failures(&data, std::fs::File::open(&args[2]).unwrap());
            continue;
        }
        let growth = mode == "grow";
        let workers = if growth {
            4
        } else {
            mode.parse::<usize>().unwrap()
        };
        trial::start();
        let out = if workers == 10 || workers == 20 {
            parallel::with_machine(Machine::of(10, 2, 20 << 20), || {
                mibz2::decode_parallel(&data, workers).unwrap()
            })
        } else {
            let reserve = if growth { 4096 } else { usize::MAX };
            let (out, refused) = decode_direct_within(&data, workers, reserve, usize::MAX).unwrap();
            assert!(!refused);
            out
        };
        trial::check(
            workers,
            growth,
            &out,
            std::fs::File::open(&args[2]).unwrap(),
        );
    }
}
