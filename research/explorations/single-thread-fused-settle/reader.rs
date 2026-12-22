//! `reader FILE ROUNDS`: the sequential reader, shipped path against the fused one
use mibz2::FUSED_1T;
use std::io::Read;
use std::sync::atomic::Ordering::Relaxed;

fn drain(data: &[u8], buf: &mut [u8], mut each: impl FnMut(&[u8])) {
    let mut r = mibz2::BzReader::new(data);
    loop {
        match r.read(buf).unwrap() {
            0 => return,
            n => each(&buf[..n]),
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let rounds: usize = a[2].parse().unwrap();
    let mut buf = vec![0u8; 64 << 10];
    let want = mibz2::decode(&data).unwrap();
    for on in [false, true] {
        FUSED_1T.store(on, Relaxed);
        let mut at = 0;
        drain(&data, &mut buf, |b| {
            assert!(want[at..at + b.len()] == *b);
            at += b.len();
        });
        assert_eq!(at, want.len());
    }
    drop(want);
    let (mut base, mut fused) = (vec![], vec![]);
    for r in 0..=rounds {
        let mut ms = [0f64; 2];
        for j in 0..2 {
            let on = (r + j) % 2 == 1;
            FUSED_1T.store(on, Relaxed);
            let t = std::time::Instant::now();
            drain(&data, &mut buf, |b| { std::hint::black_box(b); });
            ms[usize::from(on)] = t.elapsed().as_secs_f64() * 1e3;
        }
        if r > 0 {
            base.push(ms[0]);
            fused.push(ms[1]);
        }
    }
    let mut q: Vec<f64> = fused.iter().zip(&base).map(|(f, b)| f / b).collect();
    let wins = q.iter().filter(|&&x| x < 1.0).count();
    let med = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); v[v.len() / 2] };
    let m = med(&mut q);
    println!("{}\tshipped {:.1} ms\tfused {:.1} ms\tpaired {m:.4} [{:.4}, {:.4}]\twins {wins}/{rounds}\toutput identical",
        a[1].rsplit('/').next().unwrap(), med(&mut base), med(&mut fused), q[0], q[q.len() - 1]);
}
