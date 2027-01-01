//! Timed doses on the running thread. No sleeping or replacement of decoder work.
#![forbid(unsafe_code)]
use crate::trace::thread_cpu_ns;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static SCAN: AtomicU64 = AtomicU64::new(0);
static WORK: AtomicU64 = AtomicU64::new(0);
static CALL: AtomicU64 = AtomicU64::new(0);
static PAID: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub fn configure(mode: &str) {
    match mode {
        "control" | "narrow" => {}
        "scan" => SCAN.store(650, Relaxed),
        "worker" => WORK.store(1000, Relaxed),
        "consumer" => CALL.store(1350, Relaxed),
        "straggler" => WORK.store(8000, Relaxed),
        "joint" => {
            SCAN.store(650, Relaxed);
            WORK.store(1000, Relaxed);
        }
        _ => panic!("unknown dose"),
    }
}

fn spend(role: usize, us: u64) {
    if us == 0 { return; }
    let start = thread_cpu_ns();
    assert_ne!(start, u64::MAX);
    loop {
        for _ in 0..64 { std::hint::spin_loop(); }
        let elapsed = thread_cpu_ns() - start;
        if elapsed >= 1000 * us {
            PAID[role].fetch_add(elapsed, Relaxed);
            break;
        }
    }
}

pub fn scan() { spend(0, SCAN.load(Relaxed)); }
pub fn worker(i: u64) {
    let us = WORK.load(Relaxed);
    if us != 8000 || i % 16 == 0 { spend(1, us); }
}
pub fn consume() { spend(2, CALL.load(Relaxed)); }
pub fn report() {
    println!("dose {} {} {}", PAID[0].load(Relaxed), PAID[1].load(Relaxed), PAID[2].load(Relaxed));
}
