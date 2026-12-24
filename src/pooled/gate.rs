//! Research only (`stream-pool`): how many threads of a whole-block pool may run a block's back
//! half (MTF, inversion, RLE1, CRC) at once while the open kernel is refusing the blocks.
//!
//! A refused block is inverted by a walk over a table of 4 bytes a row. On the i9-10900K the
//! same walks, with the same instructions and cache misses, cost far more CPU once eight or ten
//! blocks are decoded at a time, and no more at six (docs/journal/2026-11-30-text-walk-l3/,
//! 2026-11-30-text-walk-snoop/). `StreamDecoder` runs six workers there (`parallel::shared_workers_at`);
//! a pool of one whole block a thread runs ten. Reading a block's symbols has no such table, so
//! only the back half is held: the other threads read ahead.
//!
//! Every permit is given back by `Drop`, when its block is done, failed or unwinding, and no
//! thread holds one while it waits for anything. So a waiting thread always gets one.
use std::sync::{Condvar, Mutex, MutexGuard};

use crate::bwt::OpenCells;
use crate::Scratch;

/// The least output that says anything of the route: a shorter block's table fits a core's cache
const COUNTED_FROM: usize = 256 << 10;
/// The blocks remembered, a bit each, and how many of them walked for the next to be held
const RECENT: u32 = 0b1111;
const WALKED: u32 = 3;

/// How back halves are held
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    /// The most of them at once while blocks walk (at least one)
    pub cap: usize,
    /// While blocks walk, the back halves share `cap` sets of buffers, the last one used first.
    /// Otherwise each thread keeps its own, so that the permits, passing from thread to thread,
    /// bring every thread's tables through the cache though only `cap` are in use.
    pub share: bool,
    /// Hold from the first block on, until blocks are seen not to walk
    pub from_start: bool,
    /// Once `RECENT` blocks in a row have walked, hand the rest of the input to the stream decoder that
    /// `BzReader::parallel` runs at this many threads
    pub hand_over: Option<usize>,
}

impl Hold {
    pub fn at(cap: usize) -> Self {
        Hold {
            cap,
            share: false,
            from_start: false,
            hand_over: None,
        }
    }
}

#[derive(Default)]
struct State {
    active: usize,
    waiting: usize,
    recent: u32,
    /// the blocks `recent` has had
    seen: u64,
    held: u64,
    /// the sets of buffers between two blocks that share them, the last used at the end
    spare: Vec<Scratch<OpenCells>>,
}

pub(crate) struct Gate {
    cap: usize,
    share: bool,
    state: Mutex<State>,
    cv: Condvar,
}

pub(crate) struct Permit<'a> {
    gate: &'a Gate,
    walked: Option<bool>,
    /// the shared buffers it decodes in, if not its thread's own
    pub(crate) shared: Option<Scratch<OpenCells>>,
}

impl State {
    fn walking(&self) -> bool {
        (self.recent & RECENT).count_ones() >= WALKED
    }

    fn full(&self, cap: usize) -> bool {
        self.active >= cap && self.walking()
    }
}

impl Gate {
    pub(crate) fn new(hold: Hold) -> Self {
        Gate {
            cap: hold.cap.max(1),
            share: hold.share,
            state: Mutex::new(State {
                recent: if hold.from_start { RECENT } else { 0 },
                ..State::default()
            }),
            cv: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn enter(&self) -> Permit<'_> {
        let mut st = self.lock();
        st.held += u64::from(st.full(self.cap));
        while st.full(self.cap) {
            st.waiting += 1;
            st = self.cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.waiting -= 1;
        }
        st.active += 1;
        let shared = (self.share && st.walking()).then(|| st.spare.pop().unwrap_or_default());
        Permit {
            gate: self,
            walked: None,
            shared,
        }
    }

    /// Whether the last blocks remembered, all of them seen, all walked
    pub(crate) fn only_walks(&self) -> bool {
        let st = self.lock();
        st.recent & RECENT == RECENT && st.seen >= u64::from(RECENT.count_ones())
    }

    /// The blocks that waited
    pub(crate) fn held(&self) -> u64 {
        self.lock().held
    }
}

impl Permit<'_> {
    /// The block came to `len` bytes, and walked or not
    pub(crate) fn decoded(&mut self, len: usize, walked: bool) {
        self.walked = (len >= COUNTED_FROM).then_some(walked);
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut st = self.gate.lock();
        st.active -= 1;
        // (a panic leaves the buffers in no known state)
        let spent = self.shared.take();
        let spent = match spent {
            Some(s) if !std::thread::panicking() && st.spare.len() < self.gate.cap => {
                st.spare.push(s);
                None
            }
            s => s,
        };
        if let Some(w) = self.walked {
            st.recent = st.recent << 1 | u32::from(w);
            st.seen += 1;
        }
        let wake = st.waiting > 0 && !st.full(self.gate.cap);
        drop(st);
        if wake {
            // (all: once blocks stop walking, nobody is held)
            self.gate.cv.notify_all();
        }
        drop(spent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    fn run(gate: &Gate, blocks: usize, walked: bool, len: usize) -> usize {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for t in 0..8 {
                let (now, most) = (&now, &most);
                s.spawn(move || {
                    for i in 0..blocks {
                        let block = || {
                            let mut p = gate.enter();
                            most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                            std::thread::sleep(std::time::Duration::from_micros(200));
                            now.fetch_sub(1, SeqCst);
                            assert!((i + t) % 5 != 0, "a decode that panics, as this test asks");
                            p.decoded(len, walked);
                        };
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(block));
                    }
                });
            }
        });
        let st = gate.lock();
        assert_eq!((st.active, st.waiting), (0, 0));
        most.into_inner()
    }

    /// Walking blocks are held at the cap, the others never, and both end, panics and all
    #[test]
    fn holds_only_what_walks() {
        let gate = Gate::new(Hold::at(3));
        run(&gate, 20, false, 900_000);
        run(&gate, 20, true, 1000);
        assert_eq!(gate.held(), 0);
        for _ in 0..4 {
            gate.enter().decoded(900_000, true);
        }
        assert!(run(&gate, 40, true, 900_000) <= 3);
        assert!(gate.held() > 0);
        // (and lets go again)
        run(&gate, 40, false, 900_000);
        let held = gate.held();
        run(&gate, 20, false, 900_000);
        assert_eq!(gate.held(), held);
    }
}
