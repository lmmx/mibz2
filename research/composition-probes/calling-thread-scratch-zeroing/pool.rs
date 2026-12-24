use mibz2::REPL_ON as ON;
const WIRE: &str = "3989";
fn counts() -> String {
    String::new()
}
// pool ROUNDS CONSUME(0|1) FILE | pool which FILE
use mibz2::{
    parallel::{pool_workers, with_machine, Machine},
    BzReader, Kernels,
};
use std::{
    io::{BufRead, Read},
    sync::{atomic::Ordering::Relaxed, Arc},
    time::Instant,
};
fn run(d: &Arc<[u8]>, eat: bool) -> (usize, u64) {
    let mut r = if std::env::var("AS3989").is_ok() {
        with_machine(Machine::of(4, 2, 20 << 20), || {
            BzReader::parallel_in_memory(d.clone(), 4)
        })
    } else {
        BzReader::parallel_in_memory_as(d.clone(), 4, Some(3))
    };
    let (mut n, mut h) = (0, 0u64);
    loop {
        let b = r.fill_buf().unwrap();
        let k = b.len();
        if k == 0 {
            return (n, h);
        }
        if eat {
            let mut l = [h, 1, 2, 3];
            for w in b.chunks_exact(32) {
                for (x, w) in l.iter_mut().zip(w.chunks_exact(8)) {
                    *x = x.rotate_left(5) ^ u64::from_le_bytes(w.try_into().unwrap());
                }
            }
            h = l.iter().fold(k as u64, |t, &x| {
                (t.rotate_left(23) ^ x).wrapping_mul(0x9E3779B97F4A7C15)
            });
        }
        n += k;
        r.consume(k);
    }
}
fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").unwrap().count()
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "which" {
        let d: Arc<[u8]> = std::fs::read(&a[2]).unwrap().into();
        let m = Machine::of(4, 2, 20 << 20);
        println!(
            "Machine::of(4,2): pool_workers = {:?}; here = {:?}",
            pool_workers(4, Kernels::detect(), &m),
            pool_workers(4, Kernels::detect(), &Machine::here())
        );
        let mut b = [0u8; 1];
        let mut r = with_machine(m, || BzReader::parallel_in_memory(d.clone(), 4));
        r.read_exact(&mut b).unwrap();
        let mut names: Vec<_> = std::fs::read_dir("/proc/self/task")
            .unwrap()
            .map(|t| {
                std::fs::read_to_string(t.unwrap().path().join("comm"))
                    .unwrap()
                    .trim()
                    .to_string()
            })
            .collect();
        names.sort();
        println!("  through with_machine: {} threads {names:?}", threads());
        drop(r);
        let mut r = BzReader::parallel_in_memory_as(d, 4, Some(3));
        r.read_exact(&mut b).unwrap();
        println!("  pool given Some(3):   {} threads", threads());
        return;
    }
    let (rounds, eat) = (a[1].parse::<usize>().unwrap(), a[2] == "1");
    let d: Arc<[u8]> = std::fs::read(&a[3]).unwrap().into();
    let (mut q, mut t) = (vec![], [vec![], vec![]]);
    let mut want = None;
    for r in 0..=rounds {
        let mut ms = [0.0; 2];
        for i in 0..2 {
            let arm = (r + i) % 2;
            ON.store(arm as _, Relaxed);
            let at = Instant::now();
            let x = run(&d, eat);
            ms[arm] = at.elapsed().as_secs_f64() * 1e3;
            assert_eq!(*want.get_or_insert(x), x);
        }
        if r > 0 {
            q.push((ms[1] / ms[0]).ln());
            for i in 0..2 {
                t[i].push(ms[i]);
            }
        }
    }
    let n = q.len() as f64;
    let m = q.iter().sum::<f64>() / n;
    let e = 2.07 * (q.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
    for v in &mut t {
        v.sort_by(f64::total_cmp);
    }
    println!("{} consumer={} {:16} n={rounds} off {:6.1} on {:6.1} ms ratio {:.4} [{:.4}, {:.4}] counts {}", WIRE, a[2], a[3].rsplit('/').next().unwrap(), t[0][t[0].len()/2], t[1][t[1].len()/2], m.exp(), (m-e).exp(), (m+e).exp(), counts());
}
