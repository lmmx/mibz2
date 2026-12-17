//! x4-dig driver (research only): repeat the compressed corpus REPEAT times, check one
//! `decode_parallel` call byte for byte against serial `mibz2::decode` (VERIFY=1), then time
//! ROUNDS calls, printing per call: API wall, in-API user/sys (getrusage RUSAGE_SELF deltas
//! around the call) and minor faults.
//! usage: x4dig FILE REPEAT WORKERS ROUNDS
use std::time::Instant;
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Tv { s: i64, us: i64 }
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru { utime: Tv, stime: Tv, rest: [i64; 14] }
extern "C" { fn getrusage(who: i32, r: *mut Ru) -> i32; }
fn ru() -> Ru { let mut r = Ru::default(); unsafe { getrusage(0, &mut r) }; r }
fn us(t: Tv) -> f64 { t.s as f64 * 1e6 + t.us as f64 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (file, repeat, workers, rounds) = (&a[1], a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap(), a[4].parse::<usize>().unwrap());
    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();
    if std::env::var("VERIFY").map(|v| v == "1").unwrap_or(false) {
        let reference = mibz2::decode(&data).unwrap();
        let out = mibz2::dig_direct(&data, workers).expect("direct attempt accepted");
        assert!(out == reference, "direct attempt differs from mibz2::decode");
        assert!(mibz2::decode_parallel(&data, workers).unwrap() == reference);
        // malformed input: truncations and bit flips must give the same Result kind as serial
        let mut cases = 0;
        for cut in [data.len() / 3, data.len() / 2, data.len() - 1, 1000] {
            let d = &data[..cut];
            let s = mibz2::decode(d).map(|v| v.len()).map_err(|e| format!("{e:?}"));
            let p = mibz2::decode_parallel(d, workers).map(|v| v.len()).map_err(|e| format!("{e:?}"));
            assert_eq!(s, p, "truncation {cut}");
            if let Some(o) = mibz2::dig_direct(d, workers) { assert_eq!(s, Ok(o.len())); }
            cases += 1;
        }
        for at in [data.len() / 5, data.len() / 2 + 12345, data.len() - 20] {
            let mut d = data.clone(); d[at] ^= 0x10;
            let s = mibz2::decode(&d).map(|v| v.len()).map_err(|e| format!("{e:?}"));
            let p = mibz2::decode_parallel(&d, workers).map(|v| v.len()).map_err(|e| format!("{e:?}"));
            assert_eq!(s, p, "flip {at}");
            if let Some(o) = mibz2::dig_direct(&d, workers) { assert_eq!(s, Ok(o.len())); }
            cases += 1;
        }
        let again = mibz2::dig_direct(&data, workers).expect("direct attempt accepted (second call)");
        assert!(again == reference, "second direct call differs from mibz2::decode");
        eprintln!("VERIFY_OK {} bytes (two direct calls), {cases} malformed cases agree", out.len());
    }
    if std::env::var("WARM").is_ok() {
        let w = mibz2::dig_direct(&data, workers).expect("warm call");
        drop(w);
    }
    for round in 0..rounds {
        let r0 = ru();
        let t0 = Instant::now();
        let out = if std::env::var("PUBLIC").is_ok() { mibz2::decode_parallel(&data, workers).unwrap() } else { mibz2::dig_direct(&data, workers).unwrap() };
        let api = t0.elapsed().as_secs_f64();
        let r1 = ru();
        let n = out.len();
        drop(out);
        let user = (us(r1.utime) - us(r0.utime)) / 1e3;
        let sys = (us(r1.stime) - us(r0.stime)) / 1e3;
        println!("{{\"round\":{round},\"api_ms\":{:.3},\"user_ms\":{user:.1},\"sys_ms\":{sys:.1},\"core_ms\":{:.1},\"minflt\":{},\"out\":{n}}}", api * 1e3, user + sys, r1.rest[4] - r0.rest[4]);
    }
}
