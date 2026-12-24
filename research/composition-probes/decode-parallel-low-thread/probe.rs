//! Staged only: `probe ARM THREADS LAPS FILE...`. One process decodes every FILE once a lap, in order,
//! each output freed after its call, and prints one JSON line. The first call is a new process's first.
//!   api     `decode_parallel`
//!   reader  `BzReader::parallel_in_memory`, `read_to_end` into a new `Vec` for each call
//!   late    `decode_parallel` on FILE with one bit of its last block flipped: an error, late
//! `probe errors THREADS FILE...`: a digest of `decode_parallel`'s results on damaged copies of FILE.
//! `probe hash NAME < BYTES`: the hash the rows carry.
//! `LT_SHARED=1` takes the dispatch of an unpinned 10-core machine (a VM only: such a row is void on
//! the workstation).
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

fn damaged(d: &[u8], x: &mut u64) -> Vec<Vec<u8>> {
    let mut next = |n: usize| {
        *x ^= *x << 13;
        *x ^= *x >> 7;
        *x ^= *x << 17;
        (*x % n as u64) as usize
    };
    let mut v: Vec<Vec<u8>> = [0, 1, 3, 4, 5, 9, 10, 14, d.len() - 11, d.len() - 4, d.len() - 1]
        .iter()
        .map(|&n| d[..n.min(d.len())].to_vec())
        .collect();
    for tail in [&b"junk"[..], b"B", b"BZh", b"BZh9", b"BZh91AY&SY", &[0; 512], &d[..20], &d[..d.len() / 2]] {
        v.push([d, tail].concat());
    }
    for _ in 0..40 {
        v.push(d[..next(d.len())].to_vec());
    }
    for i in 0..120 {
        let mut b = d.to_vec();
        // (a third of them in the headers, a third at the end, a third anywhere)
        let at = match i % 3 {
            0 => next(64.min(d.len())),
            1 => d.len() - 1 - next(64.min(d.len())),
            _ => next(d.len()),
        };
        b[at] ^= 1 << next(8);
        v.push(b);
    }
    // a second stream damaged, a first stream damaged, and a level that lies
    let mut late = [d, d].concat();
    late[d.len() + d.len() / 2] ^= 4;
    let mut early = [d, d].concat();
    early[d.len() / 2] ^= 4;
    let mut level = d.to_vec();
    level[3] = b'1';
    v.extend([late, early, level]);
    v
}

fn main() {
    let shared = std::env::var("LT_SHARED").is_ok();
    if shared {
        with_machine(Machine::of(10, 2, 20 << 20), || run(true))
    } else {
        run(false)
    }
}

fn run(shared: bool) {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arm = a[0].as_str();
    if arm == "hash" {
        let mut v = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut v).unwrap();
        println!("\"{}\": [{}, \"{:016x}\"]", a[1], v.len(), hash(&v));
        return;
    }
    let threads: usize = a[1].parse().unwrap();
    if arm == "errors" {
        let (mut x, mut said, mut errors, mut cases) = (0x9e37_79b9_7f4a_7c15u64, String::new(), 0, 0);
        for f in &a[2..] {
            for d in damaged(&std::fs::read(f).unwrap(), &mut x) {
                cases += 1;
                match mibz2::decode_parallel(&d, threads) {
                    Ok(v) => said += &format!("{} {:016x}\n", v.len(), hash(&v)),
                    Err(e) => {
                        errors += 1;
                        said += &format!("{e:?} {e}\n");
                    }
                }
            }
        }
        println!("{{\"cases\":{cases},\"errors\":{errors},\"digest\":\"{:016x}\"}}", hash(said.as_bytes()));
        return;
    }
    let laps: usize = a[2].parse().unwrap();
    // (leaked, for every arm: the reader wants its input `'static`)
    let files: Vec<&'static [u8]> = a[3..]
        .iter()
        .map(|f| {
            let mut v = std::fs::read(f).unwrap();
            if arm == "late" {
                let at = v.len() - 3000;
                v[at] ^= 1;
            }
            &*v.leak()
        })
        .collect();
    // wake the cores, as `ab --prespin-ms 100` does
    std::thread::scope(|s| {
        for _ in 0..threads {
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
    for lap in 0..laps {
        for (i, d) in files.iter().enumerate() {
            let u = usage();
            let t = Instant::now();
            let out = match arm {
                "api" | "late" => mibz2::decode_parallel(d, threads).map_err(|e| e.to_string()),
                "reader" => {
                    let mut v = Vec::new();
                    let mut r = mibz2::BzReader::parallel_in_memory(*d, threads);
                    std::io::Read::read_to_end(&mut r, &mut v).expect("reader");
                    drop(r); // (its threads and buffers are part of the call)
                    Ok(v)
                }
                _ => panic!("unknown arm {arm}"),
            };
            let call = ms(t);
            let v = usage();
            let (n, spare, h) = match &out {
                Ok(o) => (o.len(), o.capacity() - o.len(), hash(o)),
                Err(e) => (0, 0, hash(e.as_bytes())),
            };
            assert_eq!(out.is_err(), arm == "late");
            let t = Instant::now();
            drop(out);
            let free = ms(t);
            calls.push(format!(
                "{{\"lap\":{lap},\"file\":{i},\"out\":{n},\"spare\":{spare},\"hash\":\"{h:016x}\",\"call_ms\":{call:.3},\"free_ms\":{free:.3},\"user_ms\":{:.1},\"sys_ms\":{:.1},\"minflt\":{}}}",
                v.0 - u.0, v.1 - u.1, v.2 - u.2,
            ));
        }
    }
    println!(
        "{{\"mode\":\"{arm}\",\"threads\":{threads},\"shared\":{shared},\"start_rss_kib\":{start_rss},\"hwm_kib\":{},\"calls\":[{}]}}",
        status("VmHWM:"),
        calls.join(","),
    );
}
