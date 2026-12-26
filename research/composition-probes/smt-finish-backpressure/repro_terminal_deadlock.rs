//! Minimal deterministic reproducer for the terminal `finish_cv` wakeup deadlock
//! in `research/direct-plan-finish-split/candidate_smt.rs` (`0d055ac5`).
//!
//! Run with:
//!   rustc -O repro_terminal_deadlock.rs -o /tmp/repro_deadlock
//!   timeout 2 /tmp/repro_deadlock bug    # exits 124 (DEADLOCK)
//!   timeout 2 /tmp/repro_deadlock fixed  # exits 0 immediately
//!
//! Mirrors `candidate_smt.rs` lines 58-60 (`take_finish` only notifies `finish_cv`
//! if `st.pending.get(st.front).is_some_and(Option::is_some)`, skipping notification
//! when `st.front == st.pending.len()`) and lines 167-172 (`run_plan` only notifies
//! one waiter via `finish_cv.notify_one()`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

struct State {
    front: usize,
    pending: Vec<bool>,
    done: bool,
}

fn run(fix_terminal_wake: bool) {
    let f_n = 6usize;
    let n = 4usize;
    let m = Mutex::new(State {
        front: 0,
        pending: vec![false; n],
        done: false,
    });
    let finish_cv = Condvar::new();
    let waiters = AtomicUsize::new(0);

    std::thread::scope(|s| {
        for _ in 0..f_n {
            s.spawn(|| {
                let mut st = m.lock().unwrap();
                loop {
                    let i = st.front;
                    if st.done || i == st.pending.len() {
                        if fix_terminal_wake {
                            finish_cv.notify_all();
                        }
                        return;
                    }
                    if st.pending[i] {
                        st.pending[i] = false;
                        st.front += 1;
                        if fix_terminal_wake && st.front == st.pending.len() {
                            finish_cv.notify_all();
                        } else if st.pending.get(st.front).copied().unwrap_or(false) {
                            finish_cv.notify_one();
                        }
                        drop(st);
                        std::thread::sleep(Duration::from_millis(5));
                        st = m.lock().unwrap();
                        continue;
                    }
                    waiters.fetch_add(1, Ordering::SeqCst);
                    st = finish_cv.wait(st).unwrap();
                }
            });
        }

        while waiters.load(Ordering::SeqCst) < f_n {
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(20));

        for i in 0..n {
            let mut st = m.lock().unwrap();
            st.pending[i] = true;
            if i == st.front {
                finish_cv.notify_one();
            }
            drop(st);
            std::thread::sleep(Duration::from_millis(10));
        }
        eprintln!("all {n} blocks published; joining {f_n} Finish helpers (fix={fix_terminal_wake})...");
    });
    eprintln!("PASS: all {f_n} helpers exited cleanly (fix={fix_terminal_wake})");
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "bug".to_string());
    match mode.as_str() {
        "bug" => run(false),
        "fixed" => run(true),
        other => panic!("usage: repro_terminal_deadlock [bug|fixed], got {}", other),
    }
}
