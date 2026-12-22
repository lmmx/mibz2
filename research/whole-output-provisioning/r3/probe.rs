//! Staged only: `probe ARM WORKERS LAPS FILE...`. One process decodes every FILE once a lap, in
//! order, and prints one JSON line with every call. Lap 0 starts from a new process: its first
//! call is the first call.
//!   api      the public `decode_parallel` (stage.py adds a route marker to it)
//!   0        its direct route, staged: every resource made for the call
//!   B S W    the destination, the scratch and block buffers, or the threads kept; also SW, BSW
//!   slice    a kept slice: a file that does not fit is refused, decoded fresh, and that is kept
//!   resize copy replace map    a kept room that grows (`room.rs`)
//!   roomy    a kept 1 GiB room, made in the first call
use mibz2::placed::contiguous::{attempt_room, Scratches};
use mibz2::room::{self, Crew, How, Kept, Map, Room};
use std::sync::atomic::Ordering::Relaxed;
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
fn counters() -> [u64; 7] {
    [&room::EPOCHS, &room::GROWS, &room::COPIED, &room::ZEROED, &room::USED, &room::WARM, &room::CREWED]
        .map(|x| x.load(Relaxed))
}
fn status(key: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok()).unwrap()
}
/// `attempt_budget` as shipped: a fresh destination, trimmed to the output.
fn fresh(d: &[u8], workers: usize, s: Option<&mut Scratches>, c: Option<&Crew>) -> Vec<u8> {
    let mut r = Kept { v: Vec::new(), how: How::Refuse };
    let n = attempt_room(d, workers, &mut r, s, c).expect("the direct route refused");
    r.v.truncate(n);
    r.v.shrink_to_fit();
    r.v
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (arm, workers, laps) = (a[0].as_str(), a[1].parse::<usize>().unwrap(), a[2].parse::<usize>().unwrap());
    if arm == "hash" {
        // the pinned expectation: `hash` of files libbzip2 decoded (expected.json)
        for f in &a[3..] {
            let v = std::fs::read(f).unwrap();
            println!("{} {} {:016x}", f.rsplit('/').next().unwrap(), v.len(), hash(&v));
        }
        return;
    }
    let letters = arm.bytes().all(|b| b"BSW".contains(&b));
    let has = |c| letters && arm.contains(c);
    let files: Vec<Vec<u8>> = a[3..].iter().map(|f| std::fs::read(f).unwrap()).collect();
    let mut scratch = Scratches::default();
    let mut crew = None;
    let mut kept: Option<Box<dyn Room>> = match arm {
        "resize" => Some(Box::new(Kept { v: Vec::new(), how: How::Resize })),
        "copy" => Some(Box::new(Kept { v: Vec::new(), how: How::Copy })),
        "replace" => Some(Box::new(Kept { v: Vec::new(), how: How::Replace })),
        "map" => Some(Box::new(Map::new())),
        "slice" => None,
        "roomy" => None,
        _ if has('B') => Some(Box::new(Kept { v: Vec::new(), how: How::Copy })),
        "api" | "0" => None,
        _ if letters => None,
        _ => panic!("unknown arm {arm}"),
    };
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
    let mut calls = Vec::new();
    let mut seen = vec![None; files.len()];
    for lap in 0..laps {
        for (i, d) in files.iter().enumerate() {
            let before = counters();
            let u = usage();
            let t = Instant::now();
            if has('W') && crew.is_none() {
                crew = Some(Crew::new(workers));
            }
            if arm == "roomy" && kept.is_none() {
                kept = Some(Box::new(Kept { v: vec![0; 1 << 30], how: How::Copy }));
            }
            let mut own = None;
            let mut refused = false;
            let n = if arm == "api" {
                let v = mibz2::decode_parallel(d, workers).expect("decode_parallel");
                assert!(room::DIRECT.load(Relaxed), "decode_parallel left the direct route");
                let n = v.len();
                own = Some(v);
                n
            } else if arm == "slice" {
                let fit = kept.as_mut().and_then(|r| attempt_room(d, workers, r.as_mut(), None, None));
                fit.unwrap_or_else(|| {
                    refused = kept.take().is_some();
                    let v = fresh(d, workers, None, None);
                    let n = v.len();
                    kept = Some(Box::new(Kept { v, how: How::Refuse }));
                    n
                })
            } else {
                let s = has('S').then_some(&mut scratch);
                match kept.as_mut() {
                    Some(r) => attempt_room(d, workers, r.as_mut(), s, crew.as_ref()).expect("the direct route refused"),
                    None => {
                        let v = fresh(d, workers, s, crew.as_ref());
                        let n = v.len();
                        own = Some(v);
                        n
                    }
                }
            };
            let call = t.elapsed().as_secs_f64() * 1e3;
            let v = usage();
            let after = counters();
            let h = hash(match &own {
                Some(v) => v,
                None => &kept.as_mut().unwrap().bytes()[..n],
            });
            assert!(*seen[i].get_or_insert(h) == h, "lap {lap} file {i} differs");
            let t = Instant::now();
            drop(own);
            let free = t.elapsed().as_secs_f64() * 1e3;
            let d: Vec<u64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
            calls.push(format!(
                "{{\"lap\":{lap},\"file\":{i},\"out\":{n},\"hash\":\"{h:016x}\",\"call_ms\":{call:.3},\"free_ms\":{free:.3},\"user_ms\":{:.1},\"sys_ms\":{:.1},\"minflt\":{},\"epochs\":{},\"grows\":{},\"copied\":{},\"zeroed\":{},\"used\":{},\"warm\":{},\"crewed\":{},\"refused\":{refused},\"idle_rss_kib\":{}}}",
                v.0 - u.0, v.1 - u.1, v.2 - u.2, d[0], d[1], d[2], d[3], d[4], d[5], d[6], status("VmRSS:"),
            ));
        }
    }
    let t = Instant::now();
    drop((kept, scratch, crew));
    println!(
        "{{\"arm\":\"{arm}\",\"workers\":{workers},\"forced\":{},\"hwm_kib\":{},\"last_free_ms\":{:.3},\"calls\":[{}]}}",
        room::forced().map_or("null".into(), |n| n.to_string()),
        status("VmHWM:"),
        t.elapsed().as_secs_f64() * 1e3,
        calls.join(",")
    );
}
