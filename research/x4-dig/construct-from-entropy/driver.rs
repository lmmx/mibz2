//! x4-dig construct-from-entropy driver (staged copies only).
//!   dig verify CORPUS COPIES WORKERS
//!   dig bench  CORPUS COPIES WORKERS REPS
//! Times `mibz2::dig_direct` = attempt_budget with production fallback charged.
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Rusage { utime: [i64; 2], stime: [i64; 2], rest: [i64; 14] }
extern "C" { fn getrusage(who: i32, usage: *mut Rusage) -> i32; }
fn rusage() -> (f64, f64) {
    let mut r = Rusage::default();
    // SAFETY: valid out-parameter for Linux LP64 struct rusage.
    unsafe { getrusage(0, &mut r) };
    let sec = |t: [i64; 2]| t[0] as f64 + t[1] as f64 * 1e-6;
    (sec(r.utime), sec(r.stime))
}
fn minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &s[s.rfind(')').unwrap() + 2..];
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let corpus = std::fs::read(&a[2]).unwrap();
    let copies: usize = a[3].parse().unwrap();
    let workers: usize = a[4].parse().unwrap();
    let mut data = Vec::with_capacity(corpus.len() * copies);
    for _ in 0..copies { data.extend_from_slice(&corpus); }
    match a[1].as_str() {
        "verify" => {
            let one = mibz2::decode(&corpus).expect("serial");
            let (out, used) = mibz2::dig_direct(&data, workers).expect("decode");
            assert!(used > 0, "direct route refused");
            assert_eq!(out.len(), one.len() * copies);
            for c in out.chunks(one.len()) { assert!(c == one.as_slice(), "mismatch"); }
            drop(out);
            for cut in [1usize, 17, 1024, corpus.len() / 2] {
                let t = &corpus[..corpus.len() - cut];
                assert_eq!(mibz2::dig_direct(t, workers).map(|_| ()).map_err(|e| format!("{e:?}")),
                           mibz2::decode(t).map(|_| ()).map_err(|e| format!("{e:?}")), "cut {cut}");
            }
            for frac in [8usize, 4, 3, 2] {
                let mut bad = corpus.clone();
                let p = bad.len() / frac;
                bad[p] ^= 0x08;
                assert_eq!(mibz2::dig_direct(&bad, workers).map(|v| v.0).map_err(|e| format!("{e:?}")),
                           mibz2::decode(&bad).map_err(|e| format!("{e:?}")), "flip {p}");
            }
            let mut bad = corpus.clone();
            let p = bad.len() - 2;
            bad[p] ^= 0x40;
            assert!(mibz2::dig_direct(&bad, workers).is_err());
            println!("{{\"verify\":true,\"used\":{used},\"bytes\":{}}}", one.len() * copies);
        }
        "bench" => {
            let reps: usize = a[5].parse().unwrap();
            for rep in 0..reps {
                let f0 = minflt();
                let (u0, s0) = rusage();
                let t0 = Instant::now();
                let (out, used) = mibz2::dig_direct(&data, workers).expect("decode");
                let api = t0.elapsed().as_secs_f64() * 1e3;
                let (u1, s1) = rusage();
                let f1 = minflt();
                let g = out[0] ^ out[out.len() / 2] ^ out[out.len() - 1];
                let len = out.len();
                drop(out);
                println!("{{\"rep\":{rep},\"used\":{used},\"bytes\":{len},\"api_ms\":{api:.3},\"user_ms\":{:.3},\"sys_ms\":{:.3},\"core_ms\":{:.3},\"minflt\":{},\"g\":{g}}}",
                    (u1-u0)*1e3, (s1-s0)*1e3, (u1-u0+s1-s0)*1e3, f1-f0);
            }
        }
        _ => panic!("mode"),
    }
}
