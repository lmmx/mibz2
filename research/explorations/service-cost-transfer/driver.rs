//! The service-cost run's driver (README.md): research/explorations/critical-path-model/i9/driver.rs with one
//! addition. Each call also reports the process's processor time, over every thread, between the same two points.
//! It uses public items only, so it builds in the unmodified release.
//!
//! `sct_driver FILE MODE THREADS CALLS OUT_BYTES [CORES]`
#![allow(unexpected_cfgs)] // (an older release does not list `recal_machine`)
use std::io::{BufRead, Cursor};
use std::time::Duration;

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}
extern "C" {
    fn clock_gettime(clock: i32, at: *mut Timespec) -> i32;
}

/// Nanoseconds of processor time of the whole process (`CLOCK_PROCESS_CPUTIME_ID`)
fn cpu() -> u64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: as `now`
    let r = unsafe { clock_gettime(2, &mut t) };
    assert_eq!(r, 0, "clock_gettime");
    Duration::new(t.sec as u64, t.nsec as u32).as_nanos() as u64
}

/// Nanoseconds on `CLOCK_MONOTONIC`
fn now() -> u64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is a valid `struct timespec` of 64-bit Linux, and lives across the call
    let r = unsafe { clock_gettime(1, &mut t) };
    assert_eq!(r, 0, "clock_gettime");
    Duration::new(t.sec as u64, t.nsec as u32).as_nanos() as u64
}

/// FNV-1a over 8-byte words, whatever pieces the bytes arrive in
struct Hash {
    h: u64,
    word: [u8; 8],
    held: usize,
    len: u64,
}
impl Hash {
    fn new() -> Self {
        Hash { h: 0xcbf2_9ce4_8422_2325, word: [0; 8], held: 0, len: 0 }
    }
    fn fold(&mut self, word: [u8; 8]) {
        self.h = (self.h ^ u64::from_le_bytes(word)).wrapping_mul(0x100_0000_01b3);
    }
    fn add(&mut self, mut b: &[u8]) {
        self.len += b.len() as u64;
        while self.held != 0 && !b.is_empty() {
            self.word[self.held] = b[0];
            self.held = (self.held + 1) % 8;
            b = &b[1..];
            if self.held == 0 {
                self.fold(self.word);
            }
        }
        let mut words = b.chunks_exact(8);
        for w in &mut words {
            self.fold(w.try_into().unwrap());
        }
        for &x in words.remainder() {
            self.word[self.held] = x;
            self.held += 1;
        }
    }
    fn end(mut self) -> u64 {
        if self.held != 0 {
            self.word[self.held..].fill(0);
            self.fold(self.word);
        }
        self.h ^ self.len
    }
}

/// Takes every byte a lent reader delivers, a byte a cache line: delivery without a copy
fn drain<R: BufRead>(mut r: R, held: Duration) -> (u64, u64) {
    let (mut bytes, mut sum) = (0u64, 0u64);
    loop {
        let b = r.fill_buf().expect("decode");
        let n = b.len();
        if n == 0 {
            return (bytes, sum);
        }
        sum = b.iter().step_by(64).fold(sum, |s, &x| s.wrapping_add(u64::from(x)));
        bytes += n as u64;
        if n >= 65_536 && !held.is_zero() {
            let t = std::time::Instant::now();
            while t.elapsed() < held {
                std::hint::spin_loop();
            }
        }
        r.consume(n);
    }
}

/// The hash of a lent reader's output: the readers' check, before anything is timed
fn hashed<R: BufRead>(mut r: R) -> u64 {
    let mut h = Hash::new();
    loop {
        let b = r.fill_buf().expect("decode");
        let n = b.len();
        if n == 0 {
            return h.end();
        }
        h.add(b);
        r.consume(n);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let usage = "sct_driver FILE MODE THREADS CALLS OUT_BYTES [CORES]";
    // (`BzReader::parallel` wants a source that lives as long as its threads might)
    let data: &'static [u8] = std::fs::read(a.get(1).expect(usage)).expect("the file").leak();
    let asked = a.get(2).expect(usage).as_str();
    let mode = asked.strip_suffix("-free").unwrap_or(asked);
    let free = mode != asked;
    assert!(!free || mode == "one" || mode == "whole", "{usage}");
    let (threads, calls): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let want: u64 = a[5].parse().unwrap();
    let cores: Option<usize> = a.get(6).map(|c| c.parse().unwrap());
    let run = |f: &mut dyn FnMut()| match cores {
        None => f(),
        #[cfg(recal_machine)]
        Some(c) => mibz2::parallel::with_machine(mibz2::parallel::Machine::of(c, 2, 20 << 20), || {
            mibz2::parallel::with_general_from(1, f)
        }),
        #[cfg(not(recal_machine))]
        Some(_) => panic!("CORES needs a build with --cfg recal_machine"),
    };
    let stream = || mibz2::BzReader::parallel(Cursor::new(data), threads);
    let memory = || mibz2::BzReader::parallel_in_memory(data, threads);
    let held = Duration::from_micros(std::env::var("HELD_CONSUME_US").map_or(0, |v| v.parse().unwrap()));
    let mut check = 0;
    match mode {
        "stream" => run(&mut || check = hashed(stream())),
        "memory" => run(&mut || check = hashed(memory())),
        "one" | "whole" => {}
        _ => panic!("{usage}"),
    }
    if calls == 0 {
        println!("{{\"hash\":\"{check:016x}\"}}");
    }
    for call in 0..calls {
        let (mut t0, mut t1, mut hash) = (0, 0, check);
        let (mut c0, mut c1) = (0, 0);
        let mut freed = None;
        run(&mut || match mode {
            "one" | "whole" => {
                c0 = cpu();
                t0 = now();
                let out = if mode == "one" {
                    mibz2::decode(data)
                } else {
                    mibz2::decode_parallel(data, threads)
                };
                t1 = now();
                c1 = cpu();
                let out = out.expect("decode");
                assert_eq!(out.len() as u64, want, "output length");
                let mut h = Hash::new();
                h.add(&out);
                hash = h.end();
                if free {
                    let from = now();
                    drop(out);
                    freed = Some((from, now()));
                }
            }
            _ => {
                c0 = cpu();
                t0 = now();
                let (bytes, sum) = if mode == "stream" { drain(stream(), held) } else { drain(memory(), held) };
                t1 = now();
                c1 = cpu();
                std::hint::black_box(sum);
                assert_eq!(bytes, want, "output length");
            }
        });
        println!(
            "{{\"call\":{call},\"t0\":{t0},\"t1\":{t1},\"ms\":{:.6},\"cpu\":{:.6},\"hash\":\"{hash:016x}\"}}",
            (t1 - t0) as f64 / 1e6,
            (c1 - c0) as f64 / 1e6
        );
        if let Some((from, to)) = freed {
            println!(
                "{{\"call\":{call},\"free\":true,\"t0\":{from},\"t1\":{to},\"ms\":{:.6},\"hash\":\"{hash:016x}\"}}",
                (to - from) as f64 / 1e6
            );
        }
    }
}
