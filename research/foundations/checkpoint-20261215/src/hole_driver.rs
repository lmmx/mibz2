use std::{hint::black_box, io::BufRead, sync::Arc, time::Instant};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data: Arc<[u8]> = std::fs::read(&args[1]).unwrap().into();
    let expected = std::fs::read(&args[2]).unwrap();
    let reps = args[3].parse::<usize>().unwrap();
    let workers = args[4].parse::<usize>().unwrap();
    for i in 0..reps {
        let mut at = 0usize;
        let start = Instant::now();
        if workers == 0 {
            let a = mibz2::decode(&data).unwrap();
            let ns = start.elapsed().as_nanos();
            assert!(a == expected);
            at = a.len();
            println!("serial {i} {ns} {at}");
        } else {
            let mut a =
                mibz2::BzReader::parallel_in_memory_as(data.clone(), workers + 1, Some(workers));
            loop {
                let b = a.fill_buf().unwrap();
                if b.is_empty() {
                    break;
                }
                if i == 0 {
                    assert!(b == &expected[at..at + b.len()]);
                }
                black_box(b);
                let count = b.len();
                at += count;
                a.consume(count);
            }
            drop(a);
            let ns = start.elapsed().as_nanos();
            assert_eq!(at, expected.len());
            println!("pool {workers} {i} {ns} {at}");
        }
    }
}
