//! drain FILE WORKERS REPS: the fresh direct route. One line a call: wall ns, lane-steps,
//! visits, record cycles, emit cycles, output CRC. With one worker the blocks come in a fixed
//! order, so a last line `min` sums each block's least record and emit cycles over the calls.
use mibz2::drain;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let (workers, reps): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let mut least: [Vec<u64>; 2] = [Vec::new(), Vec::new()];
    for _ in 0..reps {
        drain::take();
        for s in drain::SERIES.lock().unwrap().iter_mut() {
            s.clear();
        }
        let t = std::time::Instant::now();
        let out = drain::direct(&data, workers).expect("direct route refused");
        let ns = t.elapsed().as_nanos();
        let c = drain::take();
        let crc = mibz2::crc::crc32(&out, mibz2::Kernels::detect());
        println!("{ns} {} {} {} {} {crc:08x}", c[0], c[1], c[2], c[3]);
        for (l, s) in least.iter_mut().zip(drain::SERIES.lock().unwrap().iter()) {
            if l.is_empty() {
                l.clone_from(s);
            }
            assert_eq!(l.len(), s.len());
            l.iter_mut().zip(s).for_each(|(l, s)| *l = (*l).min(*s));
        }
    }
    if workers == 1 {
        let s = |i: usize| least[i].iter().sum::<u64>();
        println!("min {} {} {}", least[0].len(), s(0), s(1));
    }
}
