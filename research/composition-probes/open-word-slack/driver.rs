#![forbid(unsafe_code)]
use std::{cell::Cell, time::Instant};
thread_local! {
    pub(crate) static ARM:Cell<usize>=const {Cell::new(0)};
    pub(crate) static NS:Cell<u128>=const {Cell::new(0)};
    pub(crate) static BLOCKS:Cell<usize>=const {Cell::new(0)};
    pub(crate) static RETRIES:Cell<usize>=const {Cell::new(0)};
}

pub fn driver() {
    assert!(crate::Kernels::detect().avx2);
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let expected = crate::decode(&data).unwrap();
    let mut bad = data.clone();
    bad[10] ^= 1;
    for input in [&bad[..], &data[..data.len() - 23]] {
        ARM.set(0);
        let error = crate::decode(input).unwrap_err();
        for mode in [1, 2] {
            ARM.set(mode);
            assert_eq!(
                format!("{:?}", error),
                format!("{:?}", crate::decode(input).unwrap_err())
            );
        }
    }
    ARM.set(4);
    RETRIES.set(0);
    assert_eq!(
        crate::decode(&data).unwrap().as_slice(),
        expected.as_slice()
    );
    println!("fallbacks {}", RETRIES.get());
    ARM.set(3);
    assert_eq!(
        crate::decode(&data).unwrap().as_slice(),
        expected.as_slice()
    );
    println!("verified {}", expected.len());
    for round in -1i32..12 {
        for slot in 0..3 {
            let mode = (round.max(0) as usize + if round >= 6 { 2 - slot } else { slot }) % 3;
            ARM.set(mode);
            NS.set(0);
            BLOCKS.set(0);
            RETRIES.set(0);
            let start = Instant::now();
            let output = crate::decode(&data).unwrap();
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(output.as_slice(), expected.as_slice());
            println!(
                "time {round} {slot} {mode} {} {} {} {elapsed}",
                BLOCKS.get(),
                RETRIES.get(),
                NS.get()
            );
        }
    }
}
