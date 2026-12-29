use std::{hint::black_box, io::Read, sync::atomic::Ordering, time::Instant};
fn mode(a: usize) {
    mibz2::MODE.store(a, Ordering::Relaxed);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read(&args[1]).unwrap();
    let rounds: usize = args[3].parse().unwrap();
    let arms: Vec<usize> = args[4].bytes().map(|x| usize::from(x - b'0')).collect();
    let mut buf = vec![0; 65536];
    for r in 0..=rounds {
        for j in 0..arms.len() {
            let a = arms[(r + if r / arms.len() % 2 == 0 {
                j
            } else {
                arms.len() - 1 - j
            }) % arms.len()];
            mode(a);
            let start = Instant::now();
            let (ns, len) = if args[2] == "read" {
                let mut len = 0;
                {
                    let mut reader = mibz2::BzReader::new(&input[..]);
                    loop {
                        let n = reader.read(&mut buf).unwrap();
                        if n == 0 {
                            break;
                        }
                        black_box(&buf[..n]);
                        len += n;
                    }
                }
                (start.elapsed().as_nanos(), len)
            } else {
                let v = mibz2::decode(black_box(&input)).unwrap();
                (start.elapsed().as_nanos(), black_box(&v).len())
            };
            println!("{}\t{}\t{}\t{}\t{}\t{}", args[1], args[2], r, a, ns, len);
        }
    }
}
