//! Per-thread nanosecond schedstat and stage timing collector for diagnostic runs only.
//! Never compiled into timed wall binaries.
#![forbid(unsafe_code)]

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

#[derive(Clone, Debug, Default)]
pub struct ThreadSummary {
    pub role: &'static str,
    pub exec_ns: u64,
    pub run_delay_ns: u64,
    pub pcount: u64,
    pub nvcsw: u64,
    pub nivcsw: u64,
}

static RECORDS: Mutex<Vec<ThreadSummary>> = Mutex::new(Vec::new());
static SCAN_WORK_NS: AtomicU64 = AtomicU64::new(0);
static SCAN_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static WORK_DECODE_NS: AtomicU64 = AtomicU64::new(0);
static WORK_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static POOL_SCAN_NS: AtomicU64 = AtomicU64::new(0);
static POOL_DECODE_NS: AtomicU64 = AtomicU64::new(0);
static POOL_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static POOL_FINDER_NS: AtomicU64 = AtomicU64::new(0);

pub fn reset() {
    RECORDS.lock().unwrap().clear();
    for a in [
        &SCAN_WORK_NS,
        &SCAN_WAIT_NS,
        &WORK_DECODE_NS,
        &WORK_WAIT_NS,
        &POOL_SCAN_NS,
        &POOL_DECODE_NS,
        &POOL_WAIT_NS,
        &POOL_FINDER_NS,
    ] {
        a.store(0, Relaxed);
    }
}

pub fn add_scan_work(ns: u64) {
    SCAN_WORK_NS.fetch_add(ns, Relaxed);
}
pub fn add_scan_wait(ns: u64) {
    SCAN_WAIT_NS.fetch_add(ns, Relaxed);
}
pub fn add_work_decode(ns: u64) {
    WORK_DECODE_NS.fetch_add(ns, Relaxed);
}
pub fn add_work_wait(ns: u64) {
    WORK_WAIT_NS.fetch_add(ns, Relaxed);
}
pub fn add_pool_scan(ns: u64) {
    POOL_SCAN_NS.fetch_add(ns, Relaxed);
}
pub fn add_pool_decode(ns: u64) {
    POOL_DECODE_NS.fetch_add(ns, Relaxed);
}
pub fn add_pool_wait(ns: u64) {
    POOL_WAIT_NS.fetch_add(ns, Relaxed);
}
pub fn add_pool_finder(ns: u64) {
    POOL_FINDER_NS.fetch_add(ns, Relaxed);
}

pub fn stage_totals() -> [u64; 8] {
    [
        SCAN_WORK_NS.load(Relaxed),
        SCAN_WAIT_NS.load(Relaxed),
        WORK_DECODE_NS.load(Relaxed),
        WORK_WAIT_NS.load(Relaxed),
        POOL_SCAN_NS.load(Relaxed),
        POOL_DECODE_NS.load(Relaxed),
        POOL_WAIT_NS.load(Relaxed),
        POOL_FINDER_NS.load(Relaxed),
    ]
}

pub fn read_thread_self() -> (u64, u64, u64, u64, u64) {
    let sched = fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    let mut it = sched.split_whitespace();
    let exec_ns: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let run_delay_ns: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let pcount: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let status = fs::read_to_string("/proc/thread-self/status").unwrap_or_default();
    let mut nvcsw = 0u64;
    let mut nivcsw = 0u64;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
            nvcsw = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            nivcsw = rest.trim().parse().unwrap_or(0);
        }
    }
    (exec_ns, run_delay_ns, pcount, nvcsw, nivcsw)
}

pub struct Guard {
    role: &'static str,
    start: (u64, u64, u64, u64, u64),
}

impl Guard {
    pub fn new(role: &'static str) -> Self {
        Self {
            role,
            start: read_thread_self(),
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let end = read_thread_self();
        let rec = ThreadSummary {
            role: self.role,
            exec_ns: end.0.saturating_sub(self.start.0),
            run_delay_ns: end.1.saturating_sub(self.start.1),
            pcount: end.2.saturating_sub(self.start.2),
            nvcsw: end.3.saturating_sub(self.start.3),
            nivcsw: end.4.saturating_sub(self.start.4),
        };
        RECORDS.lock().unwrap().push(rec);
    }
}

pub fn take_records() -> Vec<ThreadSummary> {
    std::mem::take(&mut *RECORDS.lock().unwrap())
}
