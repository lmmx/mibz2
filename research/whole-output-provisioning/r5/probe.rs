//! r4's probe with one more arm, `reader`. Staged only: `probe ARM WORKERS LAPS FILE...`. One process decodes every FILE once a lap, in
//! order, and prints one JSON line. The first call is a new process's first.
//!   api    `decode_parallel`, each output freed after its call (the only arm of a v0.5.35 build)
//!   into   `decode_parallel_into` with one buffer kept for the whole process
//!   bare   the same, the workers' scratch not kept
//!   once   the same as `into` with a new buffer for each call, released after it
//!   reader the library as it is: `BzReader::parallel_in_memory`, `read_to_end` into one `Vec`,
//!          cleared before each call and kept for the whole process
//! `WOP_ROUTE=direct` takes the dispatch of a 10-core machine (a VM only); `general` that of a
//! 4-core one. A workstation row with either is void.
use mibz2::parallel::{with_machine, Machine};
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Usage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, r: *mut Usage) -> i32;
}
fn usage() -> (f64, f64, i64) {
    let mut r = Usage::default();
    // SAFETY: an out-parameter of the size the kernel writes on LP64
    unsafe { getrusage(0, &mut r) };
    let t = |v: [i64; 2]| v[0] as f64 * 1e3 + v[1] as f64 * 1e-3;
    (t(r.utime), t(r.stime), r.rest[4])
}
fn hash(b: &[u8]) -> u64 {
    let mut h = [0xcbf2_9ce4_8422_2325u64; 4];
    let mut it = b.chunks_exact(32);
    for c in &mut it {
        for (h, w) in h.iter_mut().zip(c.chunks_exact(8)) {
            *h = (*h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        }
    }
    let mut x = b.len() as u64;
    for v in h.into_iter().chain(it.remainder().iter().map(|&b| b as u64)) {
        x = (x ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
    }
    x
}
fn status(key: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok()).unwrap()
}
fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// A call's output, and what holds it
enum Out<'a> {
    Fresh(Vec<u8>),
    Kept(&'a [u8]),
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arm = a[0].clone();
    if arm == "hash" {
        for f in &a[1..] {
            let v = std::fs::read(f).unwrap();
            println!("{} {} {:016x}", f.rsplit('/').next().unwrap(), v.len(), hash(&v));
        }
        return;
    }
    let route = std::env::var("WOP_ROUTE").ok();
    let m = match route.as_deref() {
        Some("direct") => Machine::of(10, 2, 20 << 20),
        Some("general") => Machine::of(4, 1, 20 << 20),
        None => return run(&a, None),
        Some(r) => panic!("WOP_ROUTE={r}"),
    };
    with_machine(m, || run(&a, route.as_deref()))
}

fn run(a: &[String], route: Option<&str>) {
    let (arm, workers, laps) = (a[0].as_str(), a[1].parse::<usize>().unwrap(), a[2].parse::<usize>().unwrap());
    // (leaked, for every arm: the reader wants its input `'static`)
    let files: Vec<&'static [u8]> = a[3..].iter().map(|f| &*std::fs::read(f).unwrap().leak()).collect();
    let mut whole: Vec<u8> = Vec::new();
    #[cfg(proto)]
    let mut kept = mibz2::OutputBuffer::keeping(arm != "bare");
    assert!(cfg!(proto) || ["api", "reader"].contains(&arm), "arm {arm} needs the prototype");
    assert!(["api", "into", "bare", "once", "reader"].contains(&arm), "unknown arm {arm}");
    // wake the cores, as `ab --prespin-ms 100` does
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                let t = Instant::now();
                while t.elapsed().as_millis() < 100 {
                    std::hint::spin_loop();
                }
            });
        }
    });
    let start_rss = status("VmRSS:");
    let mut calls = Vec::new();
    let mut seen = vec![None; files.len()];
    for lap in 0..laps {
        for (i, d) in files.iter().enumerate() {
            let u = usage();
            let t = Instant::now();
            let out = match arm {
                "reader" => {
                    whole.clear();
                    let mut r = mibz2::BzReader::parallel_in_memory(*d, workers);
                    std::io::Read::read_to_end(&mut r, &mut whole).expect("reader");
                    drop(r); // (its threads and buffers are part of the call)
                    Out::Kept(&whole)
                }
                "api" => Out::Fresh(mibz2::decode_parallel(d, workers).expect("decode_parallel")),
                #[cfg(proto)]
                _ => Out::Kept(mibz2::decode_parallel_into(d, workers, &mut kept).expect("into")),
                #[cfg(not(proto))]
                _ => unreachable!(),
            };
            let call = ms(t);
            let v = usage();
            let b: &[u8] = match &out {
                Out::Fresh(v) => v,
                Out::Kept(b) => b,
            };
            let (n, h) = (b.len(), hash(b));
            assert!(*seen[i].get_or_insert(h) == h, "lap {lap} file {i} differs");
            let t = Instant::now();
            drop(out);
            #[cfg(proto)]
            if arm == "once" {
                kept.release();
            }
            let free = ms(t);
            let w = usage();
            #[cfg(proto)]
            let (direct, grows, warm) = {
                let t = kept.trace();
                (t.direct as u8, t.grows, t.warm)
            };
            #[cfg(not(proto))]
            let (direct, grows, warm) = (0, 0, 0);
            calls.push(format!(
                "{{\"lap\":{lap},\"file\":{i},\"out\":{n},\"hash\":\"{h:016x}\",\"call_ms\":{call:.3},\"free_ms\":{free:.3},\"user_ms\":{:.1},\"sys_ms\":{:.1},\"free_cpu_ms\":{:.1},\"minflt\":{},\"direct\":{direct},\"grows\":{grows},\"warm\":{warm},\"idle_rss_kib\":{}}}",
                v.0 - u.0, v.1 - u.1, w.0 - v.0 + w.1 - v.1, v.2 - u.2, status("VmRSS:"),
            ));
        }
    }
    let t = Instant::now();
    #[cfg(proto)]
    kept.release();
    drop(whole);
    let last = ms(t);
    println!(
        "{{\"arm\":\"{arm}\",\"workers\":{workers},\"route\":{},\"admitted\":{},\"start_rss_kib\":{start_rss},\"hwm_kib\":{},\"last_free_ms\":{last:.3},\"end_rss_kib\":{},\"calls\":[{}]}}",
        route.map_or("null".into(), |r| format!("\"{r}\"")),
        mibz2::parallel::whole_output_workers(workers, mibz2::Kernels::detect(), &Machine::here()).map_or(0, |n| n),
        status("VmHWM:"),
        status("VmRSS:"),
        calls.join(",")
    );
}
