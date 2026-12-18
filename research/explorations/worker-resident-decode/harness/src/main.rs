//! worker-resident-decode harness. Consumers from consume-in-worker-cache (consumers.rs,
//! unchanged). Arms:
//! - `base`: shipped `decode_parallel`, then the consumer over the whole output (the
//!   decode-then-consume baseline; the destination is freed inside the call);
//! - `res`: `parallel::resident::decode_with(.., W, consumer)` (W from the command line);
//! - `lent`: the shipped `StreamDecoder`, each block read on the calling thread with
//!   `read_block` and consumed there (no destination; #3683's lent control).
//! `run ARM CONSUMER FILE THREADS CALLS [W]` prints one JSON line a call (call 0 cold);
//! `check FILE THREADS` checks every arm, consumer and W against sequential references over
//! `mibz2::decode`'s bytes; `malformed FILE THREADS` checks errors against decode_parallel's.
mod consumers;

use mibz2::parallel::resident::{self, Consumer, Stats};
use mibz2::{Error, Kernels};
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Timeval {
    sec: i64,
    usec: i64,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RUsage {
    utime: Timeval,
    stime: Timeval,
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, usage: *mut RUsage) -> i32;
}
fn rusage() -> RUsage {
    let mut r = RUsage::default();
    // SAFETY: `r` is a writable `struct rusage` (x86-64 Linux: two timevals, fourteen longs)
    unsafe { getrusage(0, &mut r) };
    r
}
fn ms(t: Timeval) -> f64 {
    t.sec as f64 * 1e3 + t.usec as f64 / 1e3
}
fn minflt(r: &RUsage) -> i64 {
    r.rest[4] // after maxrss, ixrss, idrss, isrss
}

/// A consumer's whole result, as a digest that names it exactly
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Digest {
    None(u64),
    Hash(u32, u64),
    Nl(u64, u64, u64),
    Tok([u64; 7], u64, u64, i64, i64, i64),
}

enum Cons {
    None { bytes: u64 },
    Hash { crc: u32, len: u64 },
    Nl { local: Vec<u32>, index: Vec<u64>, at: u64 },
    Tok { st: consumers::TokState },
}

impl Cons {
    fn new(kind: &str) -> Cons {
        match kind {
            "none" => Cons::None { bytes: 0 },
            "hash" => Cons::Hash { crc: !0, len: 0 },
            "nl" => Cons::Nl { local: Vec::new(), index: Vec::new(), at: 0 },
            "tok" => Cons::Tok { st: consumers::TokState::default() },
            _ => panic!("consumer {kind}"),
        }
    }
    fn feed(&mut self, b: &[u8]) {
        match self {
            Cons::None { bytes } => *bytes += b.len() as u64,
            Cons::Hash { crc, len } => {
                *crc = consumers::crc32c_update(*crc, b);
                *len += b.len() as u64;
            }
            Cons::Nl { local, index, at } => {
                local.clear();
                consumers::newlines(b, local);
                consumers::resolve_newlines(local, *at, index);
                *at += b.len() as u64;
            }
            Cons::Tok { st } => {
                let p = consumers::tokenise(b);
                consumers::resolve_tok(st, &p);
            }
        }
    }
    fn digest(&self) -> Digest {
        match self {
            Cons::None { bytes } => Digest::None(*bytes),
            Cons::Hash { crc, len } => Digest::Hash(!*crc, *len),
            Cons::Nl { index, .. } => Digest::Nl(
                index.len() as u64,
                index.iter().fold(0u64, |a, &x| a.wrapping_add(x)),
                index.last().copied().unwrap_or(u64::MAX),
            ),
            Cons::Tok { st } => {
                let a = &st.acc;
                Digest::Tok(a.kinds, a.sum, a.sum_sq, a.depth, a.max_depth, a.min_depth)
            }
        }
    }
}

impl Consumer for Cons {
    fn block(&mut self, _: u64, bytes: &[u8]) {
        self.feed(bytes)
    }
}

fn reference(kind: &str, data: &[u8]) -> Digest {
    match kind {
        "none" => Digest::None(data.len() as u64),
        "hash" => Digest::Hash(consumers::reference_crc32c(data), data.len() as u64),
        "nl" => {
            let v = consumers::reference_newlines(data);
            Digest::Nl(
                v.len() as u64,
                v.iter().fold(0u64, |a, &x| a.wrapping_add(x)),
                v.last().copied().unwrap_or(u64::MAX),
            )
        }
        "tok" => {
            let a = consumers::reference_tok(data);
            Digest::Tok(a.kinds, a.sum, a.sum_sq, a.depth, a.max_depth, a.min_depth)
        }
        _ => panic!(),
    }
}

/// One call of an arm: the consumer's digest and the resident drain's stats
fn call(arm: &str, kind: &str, data: &[u8], threads: usize, w: usize) -> Result<(Digest, Stats), Error> {
    match arm {
        "base" => {
            let v = mibz2::decode_parallel(data, threads)?;
            let mut c = Cons::new(kind);
            c.feed(&v);
            Ok((c.digest(), Stats::default()))
        }
        "res" => resident::decode_with(data, threads, w, Cons::new(kind)).map(|(c, s)| (c.digest(), s)),
        "lent" => {
            let dec = mibz2::StreamDecoder::new(
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads.max(1),
                Kernels::detect(),
            );
            let mut c = Cons::new(kind);
            let r = std::thread::scope(|s| {
                s.spawn(|| {
                    for ch in data.chunks(4 << 20) {
                        let mut chunk = dec.spare();
                        chunk.clear();
                        chunk.extend_from_slice(ch);
                        if dec.write(chunk).is_err() {
                            return;
                        }
                    }
                    dec.close();
                });
                let mut spent = Vec::new();
                let r = loop {
                    match dec.read_block(spent) {
                        Ok(Some(b)) => {
                            c.feed(&b);
                            spent = b;
                        }
                        Ok(None) => break Ok(()),
                        Err(e) => break Err(e),
                    }
                };
                dec.cancel();
                r
            });
            r.map(|_| (c.digest(), Stats::default()))
        }
        _ => panic!("arm {arm}"),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("run") => {
            let (arm, kind, file) = (&a[2], &a[3], &a[4]);
            let (threads, calls): (usize, usize) = (a[5].parse().unwrap(), a[6].parse().unwrap());
            let w: usize = a.get(7).map_or(2, |x| x.parse().unwrap());
            let data = std::fs::read(file).unwrap();
            for i in 0..calls {
                let r0 = rusage();
                let t = Instant::now();
                let r = call(arm, kind, &data, threads, w);
                let wall = t.elapsed().as_secs_f64() * 1e3;
                let r1 = rusage();
                let (ok, s) = match &r {
                    Ok((_, s)) => (true, *s),
                    Err(_) => (false, Stats::default()),
                };
                println!(
                    "{{\"arm\":\"{arm}\",\"consumer\":\"{kind}\",\"w\":{w},\"file\":\"{}\",\"threads\":{threads},\"call\":{i},\"wall_ms\":{wall:.3},\"user_ms\":{:.3},\"sys_ms\":{:.3},\"minflt\":{},\"ok\":{ok},\"by_owner\":{},\"by_other\":{},\"by_caller\":{},\"arena_waits\":{},\"arenas\":{},\"handoffs\":{}}}",
                    std::path::Path::new(file).file_name().unwrap().to_string_lossy(),
                    ms(r1.utime) - ms(r0.utime),
                    ms(r1.stime) - ms(r0.stime),
                    minflt(&r1) - minflt(&r0),
                    s.by_owner, s.by_other, s.by_caller, s.arena_waits, s.arenas, s.handoffs,
                );
            }
        }
        Some("check") => {
            let data = std::fs::read(&a[2]).unwrap();
            let threads: usize = a[3].parse().unwrap();
            let plain = mibz2::decode(&data).unwrap();
            let (mut ok, mut n) = (0, 0);
            for kind in ["none", "hash", "nl", "tok"] {
                let want = reference(kind, &plain);
                for (arm, w) in [("base", 2), ("lent", 2), ("res", 0), ("res", 1), ("res", 2), ("res", 4)] {
                    let got = call(arm, kind, &data, threads, w).unwrap().0;
                    n += 1;
                    let same = got == want;
                    ok += same as u32;
                    println!("{kind}\t{arm}\tw={w}\t{}", if same { "exact" } else { "DIFFERENT" });
                }
            }
            let v = resident::decode_to_vec(&data, threads).unwrap();
            n += 1;
            ok += (v == plain) as u32;
            println!("to_vec\t{}", if v == plain { "exact" } else { "DIFFERENT" });
            println!("check: {ok} of {n} exact at {threads} threads");
        }
        Some("dump") => {
            let data = std::fs::read(&a[2]).unwrap();
            let v = resident::decode_to_vec(&data, a[3].parse().unwrap()).unwrap();
            std::fs::write(&a[4], v).unwrap();
        }
        Some("malformed") => {
            let data = std::fs::read(&a[2]).unwrap();
            let threads: usize = a[3].parse().unwrap();
            let n = data.len();
            let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
            for f in [1usize, 5, 25, 50, 75, 99] {
                cases.push((format!("truncate@{f}%"), data[..n * f / 100].to_vec()));
            }
            cases.push(("truncate@-1".into(), data[..n - 1].to_vec()));
            let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
            for i in 0..40 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let mut d = data.clone();
                let byte = (x as usize) % n;
                d[byte] ^= 1 << ((x >> 32) % 8);
                cases.push((format!("flip{i}@{byte}"), d));
            }
            let spans: Vec<_> = mibz2::scan(&data).map(|r| r.unwrap()).collect();
            for (j, s) in spans.iter().enumerate().step_by((spans.len() / 8).max(1)) {
                let bit = s.start_bit + 48 + 7;
                let mut d = data.clone();
                d[(bit / 8) as usize] ^= 0x80 >> (bit % 8);
                cases.push((format!("crc-block{j}"), d));
            }
            let mut t = data.clone();
            t.extend_from_slice(b"garbage");
            cases.push(("trailing".into(), t));
            let (mut same_n, mut total) = (0, 0);
            for (name, d) in &cases {
                let want = mibz2::decode_parallel(d, threads);
                for w in [0, 1, 2] {
                    let got = resident::decode_with(d, threads, w, Cons::new("none"));
                    let same = match (&want, &got) {
                        (Ok(a), Ok((c, _))) => c.digest() == Digest::None(a.len() as u64),
                        (Err(a), Err(b)) => a.kind == b.kind && a.block == b.block,
                        _ => false,
                    };
                    total += 1;
                    same_n += same as u32;
                    fn show(e: Result<(), &Error>) -> String {
                        match e {
                            Ok(()) => "ok".to_string(),
                            Err(e) => format!("{:?} block {:?}", e.kind, e.block),
                        }
                    }
                    println!("{name}\tw={w}\t{}\tdecode_parallel: {}\tresident: {}", if same { "same" } else { "DIFFERENT" }, show(want.as_ref().map(|_| ())), show(got.as_ref().map(|_| ())));
                }
            }
            println!("malformed: {same_n} of {total} the same as decode_parallel ({} cases)", cases.len());
        }
        _ => {
            eprintln!("usage: wrd run ARM CONSUMER FILE THREADS CALLS [W] | check FILE THREADS | dump FILE THREADS OUT | malformed FILE THREADS");
            std::process::exit(2)
        }
    }
}
