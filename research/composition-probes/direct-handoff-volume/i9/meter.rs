//! Separate accounting binary only. One active call per child.
//! Workers append to private vectors. The shared book is touched at
//! phase boundaries and once per worker at exit, never per job.
#![forbid(unsafe_code)]

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;
use std::time::Instant;

type Stamp = u64;
type Table = BTreeMap<&'static str, u64>;

static ORIGIN: OnceLock<Instant> = OnceLock::new();
static BOOK: Mutex<Option<Book>> = Mutex::new(None);
thread_local! {
    static WIRE: Cell<(u64, u64)> = const { Cell::new((0,0)) };
}

fn ticks(i: Instant) -> Stamp {
    i.checked_duration_since(*ORIGIN.get().unwrap())
        .unwrap()
        .as_nanos() as u64
}

pub fn stamp() -> Stamp {
    ticks(Instant::now())
}

pub(crate) fn wired(start: Stamp) {
    let took = stamp() - start;
    WIRE.with(|w| {
        let (n, t) = w.get();
        w.set((n + 1, t + took));
    });
}

pub fn reset() {
    ORIGIN.get_or_init(Instant::now);
    WIRE.with(|w| w.set((0, 0)));
    *BOOK.lock().unwrap() = Some(Book::default());
}

fn note(f: impl FnOnce(&mut Book)) {
    f(BOOK.lock().unwrap().as_mut().unwrap());
}

#[derive(Default)]
struct Book {
    start: Stamp,
    scan_stop: Stamp,
    setup_stop: Stamp,
    alloc_stop: Stamp,
    drop_begin: Stamp,
    shrink_begin: Stamp,
    shrink_end: Stamp,
    growth: Stamp,
    blocks: usize,
    width: usize,
    active: usize,
    scans: Vec<(Stamp, Stamp)>,
    epochs: Vec<Epoch>,
}

#[derive(Default)]
struct Epoch {
    begin: Stamp,
    joined: Stamp,
    validation: Stamp,
    workers: Vec<Worker>,
}

#[derive(Clone, Copy)]
struct Job {
    index: usize,
    begin: Stamp,
    end: Stamp,
    bytes: Option<usize>,
}

pub(crate) struct Worker {
    who: ThreadId,
    begin: Stamp,
    end: Stamp,
    pub(crate) selected: usize,
    locks: u64,
    lock_ns: u64,
    waits: u64,
    wait_ns: u64,
    wire: (u64, u64),
    jobs: Vec<Job>,
}

impl Worker {
    pub(crate) fn start() -> Self {
        let begin = stamp();
        WIRE.with(|w| w.set((0, 0)));
        Self {
            who: std::thread::current().id(),
            begin,
            end: 0,
            selected: usize::MAX,
            locks: 0,
            lock_ns: 0,
            waits: 0,
            wait_ns: 0,
            wire: (0, 0),
            jobs: Vec::new(),
        }
    }

    pub(crate) fn locked(&mut self, begin: Stamp) {
        self.lock_ns += stamp() - begin;
        self.locks += 1;
    }

    pub(crate) fn waited(&mut self, begin: Stamp) {
        self.wait_ns += stamp() - begin;
        self.waits += 1;
    }

    pub(crate) fn job(&mut self, index: usize, begin: Stamp, bytes: Option<usize>) {
        let end = stamp();
        self.jobs.push(Job {
            index,
            begin,
            end,
            bytes,
        });
    }

    pub(crate) fn close(mut self) {
        self.end = stamp();
        self.wire = WIRE.with(Cell::get);
        note(|b| b.epochs.last_mut().unwrap().workers.push(self));
    }
}

pub(crate) fn attempt(width: usize) {
    let now = stamp();
    note(|b| {
        assert!(b.scans.is_empty());
        b.start = now;
        b.width = width;
    });
}

pub(crate) fn scanned(start: Stamp) {
    let end = stamp();
    note(|b| b.scans.push((start, end)));
}

pub(crate) fn discovered(blocks: usize) {
    let now = stamp();
    note(|b| {
        b.scan_stop = now;
        b.blocks = blocks;
    });
}

pub(crate) fn budget(active: usize) {
    let now = stamp();
    note(|b| {
        b.setup_stop = now;
        b.active = active;
    });
}

pub(crate) fn allocated() {
    let end = stamp();
    note(|b| b.alloc_stop = end);
}

pub(crate) fn grow(start: Stamp) {
    let n = stamp() - start;
    note(|b| b.growth += n);
}

pub(crate) fn enter() {
    let begin = stamp();
    note(|b| {
        b.epochs.push(Epoch {
            begin,
            ..Epoch::default()
        })
    });
}

pub(crate) fn joined() {
    let now = stamp();
    note(|b| b.epochs.last_mut().unwrap().joined = now);
}

pub(crate) fn validated(start: Stamp) {
    let n = stamp() - start;
    note(|b| b.epochs.last_mut().unwrap().validation = n);
}

pub(crate) fn drop_begin() {
    let now = stamp();
    note(|b| b.drop_begin = now);
}

pub(crate) fn shrink_begin() {
    let now = stamp();
    note(|b| b.shrink_begin = now);
}

pub(crate) fn shrink_end() {
    let now = stamp();
    note(|b| b.shrink_end = now);
}

const POOL: &[&str] = &[
    "pool_launch",
    "pool_cap",
    "pool_join",
    "drain",
    "plan",
    "finish",
    "lock",
    "wait",
    "dispatch",
];
const SCAN: &[&str] = &["scan_launch", "scan", "scan_skew", "scan_join"];
const OUTSIDE: &[&str] = &[
    "route",
    "budget",
    "alloc",
    "validate",
    "growth",
    "serial_other",
    "drop",
    "shrink",
    "return",
];

fn sum(v: &Table, names: &[&'static str]) -> u64 {
    names.iter().map(|&k| v[k]).sum()
}

fn elapsed(from: Stamp, until: Stamp) -> u64 {
    until
        .checked_sub(from)
        .expect("reversed clock or overlapping charges")
}

fn add(v: &mut Table, k: &'static str, x: u64) {
    *v.entry(k).or_default() += x;
}

impl Book {
    fn table(self, before: Stamp, after: Stamp) -> Table {
        let mut v = Table::default();
        for k in POOL.iter().chain(SCAN).chain(OUTSIDE) {
            v.insert(*k, 0);
        }
        let w = self.width as u64;
        let d = self.active as u64;
        assert!((1..=10).contains(&w) && d > 0 && d <= w);
        assert!(!self.epochs.is_empty() && self.blocks > 0);
        assert_eq!(self.scans.len(), self.width);
        let total = elapsed(before, after);
        v.insert("api_ns", total);
        v.insert("capacity", w * total);
        v.insert("width", w);
        v.insert("active", d);
        v.insert("epochs", self.epochs.len() as u64);
        v.insert("blocks", self.blocks as u64);
        v.insert("route", w * elapsed(before, self.start));
        let last = self.scans.iter().map(|s| s.1).max().unwrap();
        for (a, b) in self.scans {
            add(&mut v, "scan_launch", elapsed(self.start, a));
            add(&mut v, "scan", elapsed(a, b));
            add(&mut v, "scan_skew", elapsed(b, last));
        }
        v.insert("scan_join", w * elapsed(last, self.scan_stop));
        assert_eq!(sum(&v, SCAN), w * elapsed(self.start, self.scan_stop));
        v.insert("budget", w * elapsed(self.scan_stop, self.setup_stop));
        v.insert("alloc", w * elapsed(self.setup_stop, self.alloc_stop));
        let mut plans = vec![None; self.blocks];
        let mut writes = vec![None; self.blocks];
        let mut active_scopes = 0;
        let mut previous = self.alloc_stop;
        let mut validation = 0;
        for epoch in self.epochs {
            assert_eq!(epoch.workers.len(), self.active);
            assert!(previous <= epoch.begin);
            let span = elapsed(epoch.begin, epoch.joined);
            active_scopes += span;
            validation += epoch.validation;
            previous = epoch.joined + epoch.validation;
            let last = epoch.workers.iter().map(|worker| worker.end).max().unwrap();
            add(&mut v, "pool_cap", (w - d) * span);
            add(&mut v, "pool_join", d * elapsed(last, epoch.joined));
            for worker in epoch.workers {
                add(&mut v, "pool_launch", elapsed(epoch.begin, worker.begin));
                add(&mut v, "drain", elapsed(worker.end, last));
                add(&mut v, "lock", worker.lock_ns);
                add(&mut v, "locks", worker.locks);
                add(&mut v, "wait", worker.wait_ns);
                add(&mut v, "waits", worker.waits);
                add(&mut v, "wire_calls", worker.wire.0);
                add(&mut v, "wire", worker.wire.1);
                let mut occupied = worker.lock_ns + worker.wait_ns;
                let mut previous_job = worker.begin;
                for job in worker.jobs {
                    assert!(previous_job <= job.begin && job.end <= worker.end);
                    previous_job = job.end;
                    let time = elapsed(job.begin, job.end);
                    occupied += time;
                    let slot = if job.bytes.is_some() {
                        add(&mut v, "finish", time);
                        &mut writes[job.index]
                    } else {
                        add(&mut v, "plan", time);
                        &mut plans[job.index]
                    };
                    assert!(slot.replace((worker.who, job)).is_none());
                }
                add(
                    &mut v,
                    "dispatch",
                    elapsed(occupied, elapsed(worker.begin, worker.end)),
                );
            }
        }
        assert!(previous <= self.drop_begin);
        assert_eq!(sum(&v, POOL), w * active_scopes);
        assert!(v["wire"] <= v["plan"]);
        v.insert("validate", w * validation);
        v.insert("growth", w * self.growth);
        let serial = elapsed(self.alloc_stop, self.drop_begin);
        v.insert(
            "serial_other",
            w * elapsed(active_scopes + validation + self.growth, serial),
        );
        v.insert("drop", w * elapsed(self.drop_begin, self.shrink_begin));
        v.insert("shrink", w * elapsed(self.shrink_begin, self.shrink_end));
        v.insert("return", w * elapsed(self.shrink_end, after));
        assert_eq!(
            sum(&v, POOL) + sum(&v, SCAN) + sum(&v, OUTSIDE),
            v["capacity"]
        );
        let gap = v["capacity"] - v["plan"] - v["finish"];
        v.insert("gap", gap);
        let mut ready = 0;
        let mut last_write = 0;
        for (plan, finish) in plans.into_iter().zip(writes) {
            let (producer, p) = plan.expect("missing plan");
            let (consumer, f) = finish.expect("missing finish");
            last_write = last_write.max(f.end);
            let n = f.bytes.unwrap() as u64;
            add(&mut v, "plans", 1);
            add(&mut v, "finishes", 1);
            add(&mut v, "bytes", n);
            let changed = u64::from(producer != consumer);
            add(&mut v, "changed", changed);
            add(&mut v, "changed_bytes", changed * n);
            ready = ready.max(p.end);
            // The longest earlier plan must have completed. The p.end stamp
            // precedes publication. These lags overlap and never enter gap.
            add(&mut v, "prefix_lag", elapsed(p.end, ready));
            add(&mut v, "ready_lag", elapsed(ready, f.begin));
        }
        v.insert("after_last_write_ns", elapsed(last_write, after));
        v
    }
}

pub fn report(before: Instant, after: Instant) -> String {
    make_report(ticks(before), ticks(after))
}

pub fn make_report(before: Stamp, after: Stamp) -> String {
    let book = BOOK.lock().unwrap().take().unwrap();
    let v = book.table(before, after);
    let entries: Vec<_> = v.iter().map(|(k, x)| format!("\"{k}\":{x}")).collect();
    format!("{{{}}}", entries.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(who: ThreadId, a: u64, b: u64, jobs: Vec<Job>) -> Worker {
        Worker {
            who,
            begin: a,
            end: b,
            selected: 0,
            locks: 2,
            lock_ns: 3,
            waits: 1,
            wait_ns: 5,
            wire: (0, 0),
            jobs,
        }
    }

    fn job(index: usize, begin: u64, end: u64, bytes: Option<usize>) -> Job {
        Job {
            index,
            begin,
            end,
            bytes,
        }
    }

    fn order() -> Book {
        let a = std::thread::current().id();
        let b = std::thread::spawn(|| std::thread::current().id())
            .join()
            .unwrap();
        Book {
            width: 2,
            active: 2,
            blocks: 2,
            start: 110,
            scan_stop: 150,
            scans: vec![(124, 142), (115, 145)],
            setup_stop: 155,
            alloc_stop: 160,
            epochs: vec![Epoch {
                begin: 170,
                joined: 285,
                validation: 3,
                workers: vec![
                    person(
                        b,
                        182,
                        254,
                        vec![job(1, 184, 205, None), job(0, 213, 244, Some(40))],
                    ),
                    person(
                        a,
                        175,
                        281,
                        vec![job(0, 180, 210, None), job(1, 254, 280, Some(30))],
                    ),
                ],
            }],
            growth: 0,
            drop_begin: 300,
            shrink_begin: 308,
            shrink_end: 310,
        }
    }

    #[test]
    fn capacity_and_order_are_separate() {
        let t = order().table(100, 320);
        assert_eq!(t["capacity"], 440);
        assert_eq!(t["plan"], 51);
        assert_eq!(t["finish"], 57);
        assert_eq!(t["gap"], 332);
        assert_eq!(t["changed_bytes"], 70);
        assert_eq!(t["prefix_lag"], 5);
        assert_eq!(t["ready_lag"], 47);
        assert_eq!(t["scan_launch"], 19);
        assert_eq!(t["scan"], 48);
        assert_eq!(t["scan_join"], 10);
        assert_eq!(t["scan_skew"], 3);
        assert_eq!(t["pool_launch"], 17);
        assert_eq!(t["pool_join"], 8);
        assert_eq!(t["drain"], 27);
        assert_eq!(t["dispatch"], 54);
        assert_eq!(t["return"], 20);
        assert_eq!(t["validate"], 6);
    }

    #[test]
    fn growth_and_width_change() {
        let mut b = order();
        let a = std::thread::current().id();
        b.active = 1;
        b.blocks = 1;
        b.growth = 12;
        b.epochs = vec![
            Epoch {
                begin: 170,
                joined: 213,
                validation: 0,
                workers: vec![person(a, 173, 210, vec![job(0, 180, 200, None)])],
            },
            Epoch {
                begin: 240,
                joined: 285,
                validation: 3,
                workers: vec![person(a, 245, 281, vec![job(0, 251, 270, Some(9))])],
            },
        ];
        let t = b.table(100, 320);
        assert_eq!(t["growth"], 24);
        assert_eq!(t["pool_cap"], 88);
        assert_eq!(t["changed_bytes"], 0);
        assert_eq!(t["ready_lag"], 51);
        assert_eq!(t["drain"], 0);
        assert_eq!(t["gap"], 401);
    }

    #[test]
    #[should_panic]
    fn impossible_wait() {
        let mut b = order();
        b.epochs[0].workers[0].wait_ns = 1000;
        b.table(100, 320);
    }

    #[test]
    #[should_panic]
    fn duplicate_plan() {
        let mut b = order();
        b.epochs[0].workers[0].jobs[0].index = 0;
        b.table(100, 320);
    }
}
