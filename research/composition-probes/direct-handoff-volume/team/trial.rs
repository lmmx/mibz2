//! Local fixture only. One call at a time. No physical timers.
#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::*;
use std::collections::HashSet;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{current, ThreadId};

const REUSED: bool = false;

#[derive(Default)]
struct Record {
    scans: Vec<(usize, ThreadId)>,
    epochs: Vec<Vec<ThreadId>>,
    plans: Vec<(usize, u64, Plan)>,
    finishes: Vec<(usize, usize)>,
    channels: usize,
    reports: usize,
    accepted: usize,
    retired: usize,
}

static RECORD: Mutex<Option<Record>> = Mutex::new(None);
static FAULT: AtomicUsize = AtomicUsize::new(0);

fn note(f: impl FnOnce(&mut Record)) {
    f(RECORD.lock().unwrap().as_mut().unwrap());
}

fn arm(kind: usize, i: usize) {
    *RECORD.lock().unwrap() = Some(Record::default());
    FAULT.store(kind * 100 + i, Ordering::SeqCst);
}

pub fn start() {
    arm(0, 0);
}

pub(in crate::placed::contiguous) fn hit(kind: usize, i: usize) -> bool {
    i < 100
        && FAULT
            .compare_exchange(kind * 100 + i, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
}

pub(in crate::placed::contiguous) fn scan(i: usize) {
    note(|r| r.scans.push((i, current().id())));
}

pub(in crate::placed::contiguous) fn epoch() {
    note(|r| r.epochs.push(Vec::new()));
}

pub(in crate::placed::contiguous) fn worker() {
    note(|r| r.epochs.last_mut().unwrap().push(current().id()));
}

pub(in crate::placed::contiguous) fn planned(i: usize, bit: u64, plan: Plan) {
    note(|r| r.plans.push((i, bit, plan)));
}

pub(in crate::placed::contiguous) fn finished(i: usize, n: usize) {
    note(|r| r.finishes.push((i, n)));
}

pub(super) fn channel() {
    note(|r| r.channels += 1);
}
pub(super) fn reported() {
    note(|r| r.reports += 1);
}
pub(super) fn accepted() {
    note(|r| r.accepted += 1);
}
pub(super) fn retired(n: usize) {
    note(|r| r.retired += n);
}

pub fn check(request: usize, growth: bool, output: &[u8], mut raw: impl Read) {
    let mut r = RECORD.lock().unwrap().take().unwrap();
    let w = request.min(MAX_WORKERS);
    let d = r.epochs[0].len();
    let e = r.epochs.len();
    let caller = current().id();
    assert!(d > 0 && d <= w);
    if growth {
        assert!(e > 1);
    }
    r.scans.sort_unstable_by_key(|x| x.0);
    assert_eq!(r.scans.len(), w);
    assert_eq!(r.scans[0].1, caller);
    for (index, &(i, _)) in r.scans.iter().enumerate() {
        assert_eq!(index, i);
    }
    let scouting: HashSet<_> = r.scans.iter().map(|x| x.1).collect();
    assert_eq!(scouting.len(), w);
    let mut all = scouting.clone();
    let mut shared = 0;
    for (epoch, ids) in r.epochs.iter().enumerate() {
        let active: HashSet<_> = ids.iter().copied().collect();
        assert_eq!(active.len(), d);
        assert_eq!(ids.len(), d);
        assert!(active.contains(&caller));
        let reused = active.intersection(&all).count();
        if epoch == 0 {
            shared = reused;
        }
        assert_eq!(reused, if REUSED && epoch == 0 { d } else { 1 });
        all.extend(active);
    }
    let expected = (w - 1) + (e - usize::from(REUSED)) * (d - 1);
    assert_eq!(all.len() - 1, expected);
    let cost = (r.channels, r.reports, r.accepted, r.retired);
    assert_eq!(
        cost,
        if REUSED && w > 1 {
            (w, w - 1, d - 1, w - d)
        } else {
            (0, 0, 0, 0)
        }
    );
    println!(
        "call {request} {w} {d} {e} {} {shared} {} {} {} {} {} {}",
        all.len() - 1,
        r.channels,
        r.reports,
        r.accepted,
        r.retired,
        r.plans.len(),
        output.len()
    );
    r.plans.sort_unstable_by_key(|x| x.0);
    r.finishes.sort_unstable_by_key(|x| x.0);
    assert_eq!(r.finishes.len(), r.plans.len());
    let mut at = 0usize;
    let mut scratch = [0; 65536];
    for (i, ((n, bit, plan), (m, written))) in r.plans.into_iter().zip(r.finishes).enumerate() {
        assert_eq!((n, m, written), (i, i, plan.len));
        let end = at.checked_add(plan.len).unwrap();
        for chunk in output[at..end].chunks(scratch.len()) {
            let block = &mut scratch[..chunk.len()];
            raw.read_exact(block).unwrap();
            assert!(chunk == block, "different block {i}");
        }
        at = end;
        println!(
            "{i} {bit} {} {} {:08x} {}",
            plan.end, plan.level, plan.crc, plan.len
        );
    }
    assert_eq!(at, output.len());
    assert_eq!(raw.read(&mut scratch).unwrap(), 0);
}

pub fn failures(data: &[u8], raw: impl Read) {
    assert!(REUSED);
    // The malformed stream checks use the external public harness. Here
    // inject faults in successful delivery to force the rare join paths.
    for &(kind, i) in &[
        (1, 1),
        (1, 4),
        (1, 9), // spawn refused after 0, 3 or 8 starts
        (2, 0),
        (2, 1),
        (2, 9), // scanning returned no vector
        (3, 1),
        (3, 9), // panic while scanning
        (4, 1),
        (4, 9), // lost report sender
        (5, 1),
        (5, 4),
        (5, 9), // lost receiver after a good report
        (6, 0),
        (7, 0), // leader of the outstanding prefix panics
        (8, 0),
        (9, 0),
        (10, 0), // allocation refusal, setup unwind, growth refusal
    ] {
        arm(kind, i);
        let mut denied = 0;
        let result = catch_unwind(AssertUnwindSafe(|| {
            attempt_with(
                data,
                10,
                usize::MAX,
                |n| {
                    if hit(8, 0) {
                        return None;
                    }
                    assert!(!hit(9, 0), "setup panic");
                    crate::demand_zero::try_zeroed(if kind == 10 { n.min(4096) } else { n })
                },
                |v, at, n| {
                    if kind == 10 {
                        if denied == 0 {
                            assert!(hit(10, 0));
                        }
                        denied += 1;
                        return None;
                    }
                    reserve_past(v, at, n)
                },
            )
        }));
        assert_eq!(FAULT.load(Ordering::SeqCst), 0);
        if kind == 10 {
            assert!(denied > 1);
        }
        if kind == 9 {
            assert!(result.is_err());
        } else {
            assert!(matches!(result, Ok(None)));
        }
        println!("fault {kind} {i} joined");
    }
    let dense = [0x31, 0x41, 0x59, 0x26, 0x53, 0x59].repeat(MAX_BLOCKS + 64);
    for w in [1, 10] {
        start();
        assert!(attempt_budget(&dense, w, MAX_OUTPUT).is_none());
        let r = RECORD.lock().unwrap().take().unwrap();
        assert!(r.epochs.is_empty());
        println!("dense {w} refused before work");
    }
    // A transient refusal instead exercises the next, smaller reservation.
    start();
    let mut attempts = 0;
    let (out, _) = attempt_with(
        data,
        10,
        usize::MAX,
        |n| crate::demand_zero::try_zeroed(n.min(4096)),
        |v, at, n| {
            attempts += 1;
            if attempts == 1 {
                None
            } else {
                reserve_past(v, at, n)
            }
        },
    )
    .unwrap();
    assert!(attempts > 1);
    println!("retried {attempts}");
    check(10, true, &out, raw);
}
